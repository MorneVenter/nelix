class ACCOUNT feature
--^ @keyword.storage.type
--    ^ @type
--            ^ @keyword.function
    deposit (a: separate BANK)
        do
            separate a as b then
--          ^ @keyword
--                     ^ @keyword
--                          ^ @keyword
                b.put (1)
            end
        ensure
            only balance, owner
--          ^ @keyword
--               ^ @variable
--                        ^ @variable
        end
end
