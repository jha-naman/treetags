; Definition names only: constructor uses in patterns and instances are not tags.
(header module: (module) @name) @definition.module

[
  (data_type name: (name) @name)
  (newtype name: (name) @name)
  (type_synonym name: (name) @name)
  (type_family name: (name) @name)
  (data_family name: (name) @name)
  (class name: (name) @name)
] @definition.type

[
  (data_type name: (prefix_id (_) @name))
  (newtype name: (prefix_id (_) @name))
  (type_synonym name: (prefix_id (_) @name))
  (type_family name: (prefix_id (_) @name))
  (data_family name: (prefix_id (_) @name))
  (class name: (prefix_id (_) @name))
  (data_type (infix operator: [(constructor_operator) @name (infix_id (_) @name)]))
  (newtype (infix operator: [(constructor_operator) @name (infix_id (_) @name)]))
  (type_synonym (infix operator: [(constructor_operator) @name (infix_id (_) @name)]))
  (type_family (infix operator: [(constructor_operator) @name (infix_id (_) @name)]))
  (data_family (infix operator: [(constructor_operator) @name (infix_id (_) @name)]))
  (class (infix operator: [(constructor_operator) @name (infix_id (_) @name)]))
  (data_type (parens name: (name) @name))
  (newtype (parens name: (name) @name))
  (type_synonym (parens name: (name) @name))
  (type_family (parens name: (name) @name))
  (data_family (parens name: (name) @name))
  (class (parens name: (name) @name))
  (data_type (parens (infix operator: [(constructor_operator) @name (infix_id (_) @name)])))
  (newtype (parens (infix operator: [(constructor_operator) @name (infix_id (_) @name)])))
  (type_synonym (parens (infix operator: [(constructor_operator) @name (infix_id (_) @name)])))
  (type_family (parens (infix operator: [(constructor_operator) @name (infix_id (_) @name)])))
  (data_family (parens (infix operator: [(constructor_operator) @name (infix_id (_) @name)])))
  (class (parens (infix operator: [(constructor_operator) @name (infix_id (_) @name)])))
] @definition.type

[
  (data_constructor constructor: (prefix name: (constructor) @name))
  (data_constructor constructor: (prefix name: (prefix_id (_) @name)))
  (data_constructor constructor: (record name: (constructor) @name))
  (data_constructor constructor: (infix operator: [(constructor_operator) @name (infix_id (_) @name)]))
  (newtype_constructor name: (constructor) @name)
  (newtype_constructor name: (prefix_id (_) @name))
  (gadt_constructor name: (constructor) @name)
  (gadt_constructor name: (prefix_id (_) @name))
  (gadt_constructor names: (binding_list name: [(constructor) @name (prefix_id (_) @name)]))
] @definition.constructor

; As with the original basic query, type signatures provide navigation targets.
[
  (signature name: (variable) @name)
  (signature name: (prefix_id (_) @name))
  (signature names: (binding_list name: [(variable) @name (prefix_id (_) @name)]))
  (function name: (variable) @name)
  (function name: (prefix_id (_) @name))
  (function (infix operator: [(operator) @name (infix_id (_) @name)]))
  (function_head_parens name: (variable) @name)
  (function_head_parens name: (prefix_id (_) @name))
  (function_head_parens (infix operator: [(operator) @name (infix_id (_) @name)]))
  (bind name: (variable) @name)
  (bind name: (prefix_id (_) @name))
  (field name: (field_name (variable) @name))
] @definition.function
