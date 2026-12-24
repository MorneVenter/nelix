grant select on t to alice;
--^ @keyword
--    ^ @keyword
--           ^ @keyword.operator
--                ^ @keyword
select f(limit_count => 10) from t qualify a > 1;
--       ^ @variable.parameter
--                   ^ @operator
--                      ^ @constant.numeric.integer
--                                 ^ @keyword
