;; Benchmark only. A single lease size per store. The first 256 bytes
;; hold the application's 64 live offsets. A freed block holds its next link.
(module
  (memory (export "memory") 1 32)
  (global $end (mut i32) (i32.const 256))
  (global $free (mut i32) (i32.const 0))
  (global $high (export "high") (mut i32) (i32.const 256))
  (func (export "take") (param $size i32) (result i32)
    (local $p i32)
    (if (global.get $free)
      (then
        (local.set $p (global.get $free))
        (global.set $free (i32.load (local.get $p))))
      (else
        (local.set $p (global.get $end))
        (global.set $end (i32.add (local.get $p) (local.get $size)))
        (if (i32.gt_u (global.get $end) (global.get $high))
          (then (global.set $high (global.get $end))))
        (if (i32.gt_u (global.get $end) (i32.shl (memory.size) (i32.const 16)))
          (then
            (if (i32.eq (memory.grow (i32.const 1)) (i32.const -1))
              (then unreachable))))))
    (memory.fill (local.get $p) (i32.const 0) (local.get $size))
    (local.get $p))
  (func (export "give") (param $p i32)
    (i32.store (local.get $p) (global.get $free))
    (global.set $free (local.get $p)))
  (func (export "reset")
    (global.set $end (i32.const 256))
    (global.set $free (i32.const 0))))
