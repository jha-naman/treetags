;; File sourced from https://github.com/gleam-lang/tree-sitter-gleam 
;; It's under Apache License

; Functions
(function
  name: (identifier) @name) @definition.function
(external_function
  name: (identifier) @name) @definition.function

; Constants
(constant
  name: (identifier) @name) @definition.constant

; Types
(type_definition
  (type_name
    name: (type_identifier) @name)) @definition.type
(type_definition
  (data_constructors
    (data_constructor
      name: (constructor_name) @name))) @definition.constructor
(data_constructor_argument
  label: (label) @name) @definition.field
(external_type
  (type_name
    name: (type_identifier) @name)) @definition.type
(type_alias
  (type_name
    name: (type_identifier) @name)) @definition.type
