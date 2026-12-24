(define-public (send (n uint))
;;^ @keyword.function
;;              ^ @function
;;                      ^ @type
    (restrict-assets? tx-sender ((with-stx n)) (ed25519-verify 0x00 0x00 0x00)))
;;   ^ @function.builtin
;;                                ^ @function.builtin
;;                                              ^ @function.builtin
