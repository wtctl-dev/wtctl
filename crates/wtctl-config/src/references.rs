//! Checks what variables and resources refer to, across all files of a project.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use wtctl_model::{OutputName, ResourceName, SetName, VariableName};

use crate::config::NodeName;
use crate::settings::{DeclaredNamespace, DeclaredResource, DeclaredSet, DeclaredVariable, Place};
use crate::{Kinds, Problem, Template};

/// The outputs that each resource has.
type OutputNames = BTreeMap<ResourceName, Vec<OutputName>>;

/// Asks the kinds about every resource. When one of them cannot be, everything that is
/// wrong is returned.
pub(crate) fn outputs(
    namespaces: &BTreeMap<String, DeclaredNamespace>,
    kinds: &impl Kinds,
) -> Result<OutputNames, Vec<Problem>> {
    let mut outputs = BTreeMap::new();
    let mut problems = Vec::new();
    for (name, declared) in resources(namespaces) {
        let kind = &declared.resource.kind;
        match kinds.check(kind, &declared.resource.unfilled()) {
            Some(Ok(names)) => {
                outputs.insert(name, names);
            }
            Some(Err(found)) => problems.extend(found.into_iter().map(|p| declared.problem(p))),
            None => problems.push(declared.problem_of_kind(no_kind(kind, &kinds.names()))),
        }
    }
    if problems.is_empty() {
        Ok(outputs)
    } else {
        Err(problems)
    }
}

fn no_kind(kind: &str, kinds: &[&str]) -> String {
    if kinds.is_empty() {
        return format!("there is no kind `{kind}`; this wtctl knows no kind of resource yet");
    }
    let kinds = quoted(kinds.iter().copied());
    format!("there is no kind `{kind}`; the kinds are: {kinds}")
}

fn quoted<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<_> = names.map(|name| format!("`{name}`")).collect();
    names.join(", ")
}

fn resources(
    namespaces: &BTreeMap<String, DeclaredNamespace>,
) -> impl Iterator<Item = (ResourceName, &DeclaredResource)> {
    namespaces.iter().flat_map(|(namespace, content)| {
        content.resources.iter().map(|(name, resource)| {
            let name = ResourceName {
                namespace: namespace.clone(),
                name: name.clone(),
            };
            (name, resource)
        })
    })
}

/// What the config says of a node.
enum Declared<'a> {
    Variable(&'a DeclaredVariable),
    Resource(&'a DeclaredResource),
}

impl Declared<'_> {
    /// The texts that can hold references, each with its place.
    fn templates(&self) -> Vec<(Place, &Template)> {
        match self {
            Self::Variable(variable) => {
                let template = variable.value.template().into_iter();
                let template = template.map(|template| (variable.place.clone(), template));
                template.collect()
            }
            Self::Resource(resource) => resource.templates(),
        }
    }

    /// Whether a variant has it from its namespace, where its problems are reported.
    const fn is_taken_over(&self) -> bool {
        match self {
            Self::Variable(variable) => variable.is_taken_over,
            Self::Resource(_) => false,
        }
    }

    const fn place(&self) -> &Place {
        match self {
            Self::Variable(variable) => &variable.place,
            Self::Resource(resource) => &resource.place,
        }
    }
}

/// Every variable and every resource, after those it refers to. Or, when that cannot be,
/// what is wrong. `outputs` holds each resource.
pub(crate) fn order(
    namespaces: &BTreeMap<String, DeclaredNamespace>,
    outputs: &OutputNames,
) -> Result<Vec<NodeName>, Vec<Problem>> {
    let sets = namespaces.iter().flat_map(|(name, n)| n.sets(name));
    let variables = sets.flat_map(
        |DeclaredSet {
             name, variables, ..
         }| {
            variables.iter().map(move |(key, variable)| {
                let name = NodeName::Variable(name.variable(key));
                (name, Declared::Variable(variable))
            })
        },
    );
    let resources = resources(namespaces);
    let resources =
        resources.map(|(name, resource)| (NodeName::Resource(name), Declared::Resource(resource)));
    // Sorted by name, and variables first. From here on, an index stands for a node.
    let (names, nodes): (Vec<_>, Vec<_>) = variables.chain(resources).unzip();

    let mut problems = Vec::new();
    let mut refers_to = Vec::with_capacity(names.len());
    for (name, node) in names.iter().zip(&nodes) {
        let set = name.set();
        let mut missing = Vec::new();
        // Each one only once, however often the node refers to it.
        let mut found = BTreeSet::new();
        for (place, template) in node.templates() {
            let variables: BTreeSet<_> = template.variables(set).collect();
            for target in variables {
                let target = NodeName::Variable(target);
                if let Ok(index) = names.binary_search(&target) {
                    found.insert(index);
                } else if let NodeName::Variable(target) = target {
                    missing.push(missing_variable(&place, target, namespaces));
                }
            }
            let targets: BTreeSet<_> = template.outputs(set.namespace).collect();
            for (resource, output) in targets {
                let has_namespace = namespaces.contains_key(&resource.namespace);
                match outputs.get(&resource) {
                    Some(names) if names.contains(output) => {}
                    known => {
                        let message = missing_output(&resource, output, known, has_namespace);
                        missing.push(place.problem(message));
                    }
                }
                found.extend(names.binary_search(&NodeName::Resource(resource)));
            }
        }
        // A variant has everything that its namespace has. So what is missing here is missing
        // there too.
        if !node.is_taken_over() {
            problems.append(&mut missing);
        }
        refers_to.push(found.into_iter().collect());
    }

    let walk = Walk::through(&refers_to);
    let in_circle: HashSet<_> = walk.circles.iter().flatten().copied().collect();
    // Whether the same circle is there without the variant.
    let is_repeated = |circle: &[usize]| {
        circle.iter().all(|index| {
            let default = names[*index].default();
            let default = default.and_then(|name| names.binary_search(&name).ok());
            nodes[*index].is_taken_over() && default.is_some_and(|i| in_circle.contains(&i))
        })
    };
    let circles = walk.circles.iter().filter(|circle| !is_repeated(circle));
    problems.extend(circles.map(|circle| {
        // What the variant lists itself is what has to be changed.
        let start = circle.iter().position(|i| !nodes[*i].is_taken_over());
        let path = circle.iter().cycle().skip(start.unwrap_or_default());
        let path: Vec<_> = path.take(circle.len() + 1).collect();
        let names: Vec<_> = path.iter().map(|i| names[**i].to_string()).collect();
        let message = format!("it refers to itself: {}", names.join(" -> "));
        nodes[*path[0]].place().problem(message)
    }));
    if problems.is_empty() {
        Ok(walk.order.iter().map(|i| names[*i].clone()).collect())
    } else {
        Err(problems)
    }
}

const FOR_THE_TEXT: &str = "for the text `${`, write `$${`";

fn missing_variable(
    place: &Place,
    target: VariableName,
    namespaces: &BTreeMap<String, DeclaredNamespace>,
) -> Problem {
    let set = target.set();
    let SetName { namespace, variant } = set;
    let (reason, has_set) = match (namespaces.get(namespace), variant) {
        (None, _) => (format!("there is no namespace `{namespace}`"), false),
        (Some(declared), Some(variant)) if !declared.variants.contains_key(variant) => {
            (format!("`{namespace}` has no variant `{variant}`"), false)
        }
        (Some(_), _) => (format!("`{set}` has no such variable"), true),
    };
    let message = format!("it refers to `{target}`, but {reason}; {FOR_THE_TEXT}");
    Problem {
        missing_variable: has_set.then_some(target.name),
        ..place.problem(message)
    }
}

/// `known` holds the outputs that there are, if there is such a resource.
fn missing_output(
    resource: &ResourceName,
    output: &OutputName,
    known: Option<&Vec<OutputName>>,
    has_namespace: bool,
) -> String {
    let ResourceName { namespace, name } = resource;
    let output = output.as_str();
    let reason = match known {
        Some(known) => {
            let known = quoted(known.iter().map(OutputName::as_str));
            format!("`{name}` has no such output; its outputs are: {known}")
        }
        None if has_namespace => format!("`{namespace}` has no resource `{name}`"),
        None => format!("there is no namespace `{namespace}`"),
    };
    format!("it refers to `{namespace}.resource.{name}.{output}`, but {reason}; {FOR_THE_TEXT}")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    New,
    /// It is on the path from where the walk started to where it is.
    OnPath,
    Done,
}

/// A walk from each node to those it refers to, which visits each once. It
/// does not use recursion, because references can go deeper than the stack.
struct Walk {
    order: Vec<usize>,
    /// Each starts with its lowest index. No two share a node.
    circles: Vec<Vec<usize>>,
}

impl Walk {
    /// `refers_to` holds, for each node, those it refers to.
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
            // Each node, with those it refers to that are still to be visited.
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
    use std::fmt::Write;

    use wtctl_model::SetName;

    use crate::testing::Fake;
    use crate::{Config, Node, Parts, ReadError, Source};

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
        parts.finish(&Fake)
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
    fn a_variant_has_problems_of_its_own_only() {
        let api = "\
namespace: api
variables: {PORT: 1, HOST: a}
variants: {test: {variables: {PORT: 2}}}
";
        let correct = "\
namespace: web
variables: {NAME: shop, URL: '${api.test.PORT}'}
variants:
  test: {variables: {NAME: '${web.NAME}-test', URL: '${api.test.HOST}', OWN: '${NAME}'}}
";
        assert!(read(api, correct).is_ok());

        for (web, expected) in [
            // One mistake, although two variants take it over.
            (
                "variables: {A: '${NOPE}'}\nvariants: {test: {}, e2e: }",
                &["web:2: variables.A: it refers to `web.NOPE`, but `web` has no such variable"][..],
            ),
            (
                "variables: {A: '${resource.dev.URL}'}\nvariants: {test: {}}",
                &[
                    "web:2: variables.A: it refers to `web.resource.dev.URL`, but `web` has no resource",
                ],
            ),
            (
                "variables: {A: '${api.tset.PORT}'}",
                &[
                    "web:2: variables.A: it refers to `api.tset.PORT`, but `api` has no variant `tset`",
                ],
            ),
            (
                "variants: {test: {variables: {A: '${B}'}}}",
                &[
                    "web:2: variants.test.variables.A: it refers to `web.test.B`, but `web.test` has",
                ],
            ),
            (
                "variables: {A: '${B}', B: 1}\nvariants: {test: {variables: {B: '${A}'}}}",
                &["web:3: variants.test.variables.B: it refers to itself: \
                   web.test.B -> web.test.A -> web.test.B"],
            ),
            (
                "variables: {A: '${B}', B: '${A}'}\nvariants: {test: {}}",
                &["web:2: variables.A: it refers to itself: web.A -> web.B -> web.A"],
            ),
            // The namespace leads to this circle, but is not in it.
            (
                "variables: {A: '${web.test.A}'}\nvariants: {test: {}}",
                &["web:2: variables.A: it refers to itself: web.test.A -> web.test.A"],
            ),
        ] {
            let found = problems(api, &format!("namespace: web\n{web}"));
            assert_eq!(found.len(), expected.len(), "{found:?}");
            for (problem, words) in found.iter().zip(expected) {
                assert!(problem.starts_with(words), "{problem}");
            }
        }
    }

    #[test]
    fn a_variable_comes_after_those_it_refers_to() {
        let api = "namespace: api\nvariables: {A: '${B}${C}', B: '${web.D}', C: '${web.D}', E: 1}";
        let web = "namespace: web\nvariables: {D: '${environment.id}', F: '${api.E}'}";
        let config = read(api, web).unwrap();

        let needed = |namespace| {
            let needed = config.needed_by(SetName::default_of(namespace)).into_iter();
            needed.map(|(name, _)| name.to_string()).collect::<Vec<_>>()
        };
        assert_eq!(needed("api"), ["web.D", "api.B", "api.C", "api.A", "api.E"]);
        assert_eq!(needed("web"), ["web.D", "api.E", "web.F"]);
    }

    #[test]
    fn a_reference_to_an_output_names_one_that_there_is() {
        let api = "\
namespace: api
variables: {URL: '${resource.dev.URL}'}
resources:
  dev: {kind: fake, server: {host: '${web.resource.pg.HOST}'}}
";
        let web = "\
namespace: web
variables: {URL: '${api.resource.dev.URL}'}
resources:
  pg: {kind: fake}
";
        assert!(read(api, web).is_ok());

        let web = "\
namespace: web
variables:
  A: ${api.resource.dev.ULR}
  B: ${resource.dev.URL}
  C: ${apy.resource.dev.URL}
resources:
  pg:
    kind: fake
    tags:
      - ${resource.gone.URL}
      - ${NOPE}
";
        let api = "namespace: api\nresources: {dev: {kind: fake}}";
        let expected = [
            "web:3: variables.A: it refers to `api.resource.dev.ULR`, but `dev` has no such output; \
             its outputs are: `URL`, `HOST`;",
            "web:4: variables.B: it refers to `web.resource.dev.URL`, but `web` has no resource \
             `dev`;",
            "web:5: variables.C: it refers to `apy.resource.dev.URL`, but there is no namespace \
             `apy`;",
            "web:10: resources.pg.tags.0: it refers to `web.resource.gone.URL`, but `web` has no \
             resource `gone`;",
            "web:11: resources.pg.tags.1: it refers to `web.NOPE`, but `web` has no such variable;",
        ];
        let found = problems(api, web);
        assert_eq!(found.len(), expected.len(), "{found:?}");
        for (problem, words) in found.iter().zip(expected) {
            assert!(problem.starts_with(words), "{problem}");
        }
    }

    #[test]
    fn a_circle_can_go_through_resources() {
        let api = "\
namespace: api
variables:
  DB_HOST: ${resource.dev.HOST}
resources:
  dev: {kind: fake, server: {host: '${DB_HOST}'}}
  one: {kind: fake, tags: ['${web.resource.two.URL}']}
";
        let web = "\
namespace: web
resources:
  two: {kind: fake, tags: ['${api.resource.one.URL}']}
";
        assert_eq!(
            problems(api, web),
            [
                "api:3: variables.DB_HOST: it refers to itself: \
                 api.DB_HOST -> api.resource.dev -> api.DB_HOST",
                "api:6: resources.one: it refers to itself: \
                 api.resource.one -> web.resource.two -> api.resource.one",
            ]
        );
    }

    #[test]
    fn a_resource_is_sorted_with_the_variables() {
        let api = "\
namespace: api
variables: {URL: '${resource.dev.URL}', ADMIN: '${web.PASSWORD}', OTHER: 1}
resources:
  dev: {kind: fake, server: {password: '${ADMIN}', host: '${resource.pg.HOST}'}}
  pg: {kind: fake}
";
        let web = "namespace: web\nvariables: {PASSWORD: a}";
        let config = read(api, web).unwrap();
        let by_resources: Vec<_> = config
            .needed_by_resources()
            .iter()
            .map(|node| match node {
                Node::Variable(name, _) => name.to_string(),
                Node::Resource(name, _) => format!("resource {name}"),
            })
            .collect();
        assert_eq!(
            by_resources,
            [
                "web.PASSWORD",
                "api.ADMIN",
                "resource api.pg",
                "resource api.dev"
            ]
        );

        // An app needs the address of the database, and not the password of its admin.
        let config = read(
            &api.replace("ADMIN: '${web.PASSWORD}', ", "")
                .replace("${ADMIN}", "${web.PASSWORD}"),
            web,
        );
        let config = config.unwrap();
        let [api, web] = ["api", "web"].map(SetName::default_of);
        let needed = config.needed_by(api).into_iter();
        let needed: Vec<_> = needed.map(|(name, _)| name.to_string()).collect();
        assert_eq!(needed, ["api.OTHER", "api.URL"]);
        assert!(config.needs_outputs(api) && !config.needs_outputs(web));
    }

    /// References can go deeper than the stack.
    #[test]
    fn a_chain_can_have_any_length() {
        let mut api = "namespace: api\nresources:\n  r0: {kind: fake}\n".to_owned();
        for i in 1..5_000 {
            let last = i - 1;
            writeln!(api, "  r{i}: {{kind: fake, tags: ['${{V{last}}}']}}").unwrap();
        }
        api.push_str("variables:\n");
        for i in 0..5_000 {
            writeln!(api, "  V{i}: ${{resource.r{i}.URL}}").unwrap();
        }
        let config = read(&api, "namespace: web").unwrap();
        assert_eq!(config.order.len(), 10_000);
        assert_eq!(config.order[9_999].to_string(), "api.V4999");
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
            "namespace: api\nvariables: {PORT: 1}\nresources: {dev: {kind: fakes}}",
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
