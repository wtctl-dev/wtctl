//! The statements that a server gets. Each script can be run again.

use super::psql::Script;

/// Keeps the statements of this session out of the log of the server, also when one fails.
const NOT_LOGGED: &str = "\
SET log_statement = 'none';
SET log_min_error_statement = 'panic';
SET log_min_duration_statement = -1;
SET log_min_duration_sample = -1;
SET log_transaction_sample_rate = 0;
";

/// Creates the role when it is not there, and gives it its rights and its password.
pub(super) fn set_role(name: &str, password: &str) -> Script {
    let role = identifier(name);
    let create = literal(&format!("CREATE ROLE {role}"));
    let text = format!(
        "{NOT_LOGGED}\
         SELECT {create} WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = {name}) \\gexec\n\
         ALTER ROLE {role} LOGIN SUPERUSER PASSWORD {password};\n",
        name = literal(name),
        password = literal(password),
    );
    let secret = Some(password.to_owned());
    Script { text, secret }
}

/// Creates the database when it is not there. The role of the same name owns it.
///
/// The usual template can have tables in it, and cannot be copied while somebody uses it.
pub(super) fn create_database(name: &str) -> Script {
    let database = identifier(name);
    let create = literal(&format!(
        "CREATE DATABASE {database} OWNER {database} TEMPLATE template0"
    ));
    let name = literal(name);
    Script {
        text: format!(
            "SELECT {create} WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = {name}) \
             \\gexec\n"
        ),
        secret: None,
    }
}

/// Drops the database, and prints the name of each that its role still owns.
pub(super) fn drop_database(name: &str) -> Script {
    let database = identifier(name);
    let name = literal(name);
    Script {
        text: format!(
            "DROP DATABASE IF EXISTS {database} WITH (FORCE);\n\
             SELECT datname FROM pg_database JOIN pg_roles ON datdba = pg_roles.oid \
             WHERE rolname = {name} ORDER BY datname;\n"
        ),
        secret: None,
    }
}

/// Drops the role, and prints the `SQLSTATE` that this ends with. The words of the server
/// can be in any language.
pub(super) fn drop_role(name: &str) -> Script {
    let role = identifier(name);
    Script {
        text: format!("\\set ON_ERROR_STOP off\nDROP ROLE IF EXISTS {role};\n\\echo :SQLSTATE\n"),
        secret: None,
    }
}

pub(super) fn try_out() -> Script {
    Script {
        text: "SELECT 1;\n".to_owned(),
        secret: None,
    }
}

fn identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_a_hyphen_is_quoted_everywhere() {
        let scripts = [
            set_role("a-b", "secret"),
            create_database("a-b"),
            drop_database("a-b"),
            drop_role("a-b"),
        ];
        for Script { text, .. } in scripts {
            let quoted = text.matches("\"a-b\"").count() + text.matches("'a-b'").count();
            assert!(quoted > 0, "{text}");
            assert_eq!(text.matches("a-b").count(), quoted, "{text}");
        }
    }
}
