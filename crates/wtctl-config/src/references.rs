//! Checks what variables refer to, across all files of a project.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use wtctl_model::VariableName;

use crate::Problem;
use crate::settings::DeclaredNamespace;

/// Every variable, after those it refers to. Or, when that cannot be, what is
/// wrong.
pub(crate) fn order(
    namespaces: &BTreeMap<String, DeclaredNamespace>,
) -> Result<Vec<VariableName>, Vec<Problem>> {
    // Sorted by name. From here on, an index stands for a variable.
    let (names, variables): (Vec<_>, Vec<_>) = namespaces
        .iter()
        .flat_map(|(namespace, content)| {
            content.variables.iter().map(|(name, variable)| {
                let name = VariableName {
                    namespace: namespace.clone(),
                    name: name.clone(),
                };
                (name, variable)
            })
        })
        .unzip();

    let mut problems = Vec::new();
    let mut refers_to = Vec::with_capacity(names.len());
    for (name, variable) in names.iter().zip(&variables) {
        let mut found = Vec::new();
        // Each one only once, however often the variable refers to it.
        let targets: BTreeSet<_> = variable.refers_to(&name.namespace).collect();
        for target in targets {
            if let Ok(index) = names.binary_search(&target) {
                found.push(index);
            } else {
                let has_namespace = namespaces.contains_key(&target.namespace);
                let problem = variable.place.problem(missing(&target, has_namespace));
                problems.push(Problem {
                    missing_variable: has_namespace.then_some(target.name),
                    ..problem
                });
            }
        }
        refers_to.push(found);
    }

    let walk = Walk::through(&refers_to);
    problems.extend(walk.circles.iter().map(|circle| {
        let path = circle.iter().chain(circle.first());
        let path: Vec<_> = path.map(|index| names[*index].to_string()).collect();
        let message = format!("it refers to itself: {}", path.join(" -> "));
        variables[circle[0]].place.problem(message)
    }));
    if problems.is_empty() {
        Ok(walk.order.iter().map(|i| names[*i].clone()).collect())
    } else {
        Err(problems)
    }
}

fn missing(target: &VariableName, has_namespace: bool) -> String {
    let VariableName { namespace, .. } = target;
    let reason = if has_namespace {
        format!("`{namespace}` has no such variable")
    } else {
        format!("there is no namespace `{namespace}`")
    };
    format!("it refers to `{target}`, but {reason}; for the text `${{`, write `$${{`")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    New,
    /// It is on the path from where the walk started to where it is.
    OnPath,
    Done,
}

/// A walk from each variable to those it refers to, which visits each once. It
/// does not use recursion, because references can go deeper than the stack.
struct Walk {
    order: Vec<usize>,
    /// Each starts with its lowest index. No two share a variable.
    circles: Vec<Vec<usize>>,
}

impl Walk {
    /// `refers_to` holds, for each variable, those it refers to.
    fn through(refers_to: &[Vec<usize>]) -> Self {
        let mut walk = Self {
            order: Vec::with_capacity(refers_to.len()),
            circles: Vec::new(),
        };
        let mut states = vec![State::New; refers_to.len()];
        for start in 0..refers_to.len() {
            if states[start] != State::New {
                continue;
            }
            states[start] = State::OnPath;
            // Each variable, with those it refers to that are still to be visited.
            let mut path = vec![(start, refers_to[start].iter())];
            while let Some((current, rest)) = path.last_mut() {
                let Some(&next) = rest.next() else {
                    states[*current] = State::Done;
                    walk.order.push(*current);
                    path.pop();
                    continue;
                };
                match states[next] {
                    State::New => {
                        states[next] = State::OnPath;
                        path.push((next, refers_to[next].iter()));
                    }
                    State::OnPath => {
                        let path = path.iter().map(|(index, _)| *index);
                        walk.add_circle(path.skip_while(|index| *index != next).collect());
                    }
                    State::Done => {}
                }
            }
        }
        walk
    }

    fn add_circle(&mut self, mut circle: Vec<usize>) {
        let members: HashSet<_> = circle.iter().collect();
        if self.circles.iter().flatten().any(|i| members.contains(i)) {
            return;
        }
        let first = circle.iter().enumerate().min_by_key(|(_, index)| **index);
        if let Some((position, _)) = first {
            circle.rotate_left(position);
            self.circles.push(circle);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Config, Parts, ReadError, Source};

    const ROOT: &str = "project: w8n3r6ty\ninclude: [api, web]";

    /// Reads a project that includes the folders `api` and `web`.
    fn read(api: &str, web: &str) -> Result<Config, ReadError> {
        let source = |file: &str, text: &str| Source {
            file: file.to_owned(),
            text: Ok(text.to_owned()),
        };
        let mut parts = Parts::new(vec![source("root", ROOT)]).unwrap();
        let text = |folder: &str| if folder == "api" { api } else { web };
        parts.include(|folder| Ok(vec![source(folder, text(folder))]));
        parts.finish()
    }

    fn problems(api: &str, web: &str) -> Vec<String> {
        match read(api, web) {
            Err(ReadError::Invalid(problems)) => problems.iter().map(ToString::to_string).collect(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_reference_to_nothing_is_a_problem_of_the_variable_that_holds_it() {
        let api = "namespace: api\nvariables: {PORT: 1}";
        let web = "\
namespace: web
variables:
  A: ${api.PORT}
  B: ${api.PROT} and ${api.PROT}
  C: ${apy.PORT}${HOME}
";
        let found = problems(api, web);
        let [b, apy, home] = found.as_slice() else {
            panic!("{found:?}");
        };
        for (problem, words) in [
            (
                b,
                "web:4: variables.B: it refers to `api.PROT`, but `api` has no such variable",
            ),
            (
                apy,
                "web:5: variables.C: it refers to `apy.PORT`, but there is no namespace `apy`",
            ),
            (
                home,
                "web:5: variables.C: it refers to `web.HOME`, but `web` has no such variable",
            ),
        ] {
            assert!(problem.starts_with(words), "{problem}");
        }
    }

    #[test]
    fn a_circle_is_a_problem_of_its_first_variable() {
        let api = "\
namespace: api
variables:
  A: ${web.ENTRY}
  HOST: ${BASE_URL}
  BASE_URL: ${web.API_URL}${web.API_URL}
";
        // `ENTRY` is in no circle. `ONE` is in two, with `API_URL` and alone.
        let web = "\
namespace: web
variables:
  ENTRY: ${API_URL}
  API_URL: ${api.HOST}${ONE}
  ONE: ${ONE}${API_URL}
  SELF: ${web.SELF}
";
        assert_eq!(
            problems(api, web),
            [
                "api:5: variables.BASE_URL: it refers to itself: \
                 api.BASE_URL -> web.API_URL -> api.HOST -> api.BASE_URL",
                "web:5: variables.ONE: it refers to itself: web.ONE -> web.ONE",
                "web:6: variables.SELF: it refers to itself: web.SELF -> web.SELF",
            ]
        );
    }

    #[test]
    fn a_variable_comes_after_those_it_refers_to() {
        let api = "namespace: api\nvariables: {A: '${B}${C}', B: '${web.D}', C: '${web.D}', E: 1}";
        let web = "namespace: web\nvariables: {D: '${environment.id}', F: '${api.E}'}";
        let config = read(api, web).unwrap();

        let needed = |namespace| {
            let needed = config.needed_by(namespace).into_iter();
            needed.map(|(name, _)| name.to_string()).collect::<Vec<_>>()
        };
        assert_eq!(needed("api"), ["web.D", "api.B", "api.C", "api.A", "api.E"]);
        assert_eq!(needed("web"), ["web.D", "api.E", "web.F"]);
    }

    /// As in a shell, this is how a variable that the caller has is added to.
    #[test]
    fn a_variable_can_refer_to_one_of_the_shell_with_its_own_name() {
        let api = "namespace: api\nvariables: {NODE_OPTIONS: '${shell.NODE_OPTIONS} --inspect'}";
        assert!(read(api, "namespace: web").is_ok());
    }

    /// Each of these mistakes keeps a variable out of the project that is written
    /// in one of its files.
    #[test]
    fn another_mistake_does_not_make_correct_references_wrong() {
        let web = "namespace: web\nvariables: {A: '${api.PORT}'}";
        for api in [
            "namespace: api\nvariables: {PORT: 1",
            "namespace: api\nvariables: [PORT]",
            "namespace: api\nvariables: {PORT: }",
            "namespace: api\nvariables: {A: 1}\nvariables: {PORT: 1}",
            "namespace: api\nnamespaces: {api: {path: ., variables: {PORT: 1}}}",
            "variables: {PORT: 1}",
            "namespace:\nvariables: {PORT: 1}",
        ] {
            let found = problems(api, web);
            assert!(
                found.len() == 1 && found[0].starts_with("api:"),
                "{found:?}"
            );
        }
    }
}
