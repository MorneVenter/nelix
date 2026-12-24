GET https://example.org
[Options]
#^ @attribute
verbosity: debug
#^ @constant.builtin
#          ^ @constant.builtin
HTTP 200
[Asserts]
certificate "Subject" == "CN=a"
#^ @function.builtin
jsonpath "$.a" isList
#^ @function.builtin
#              ^ @keyword.operator
