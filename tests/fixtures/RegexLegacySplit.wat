;; Compatibility test for archived modules generated before RegexSplit.
(module
  (type $chars (array (mut i16)))
  (type $string (struct (field (mut (ref null $chars)))))
  (type $strings (array (mut (ref null $string))))
  (import "javawc:archive-runtime" "split-string" (func $split
    (param (ref array) (ref array) i32 (ref array) (ref struct)) (result arrayref)))
  (func $apply (param $pattern (ref $chars)) (result arrayref)
    (call $split
      (array.new_fixed $chars 3 (i32.const 0xd800) (i32.const 98) (i32.const 99))
      (local.get $pattern) (i32.const -1)
      (array.new_default $strings (i32.const 0)) (struct.new_default $string)))
  (func (export "_start")
    (local $parts (ref null $strings))
    ;; (?=b) must split before b without changing the unpaired surrogate.
    (local.set $parts (ref.cast (ref $strings) (call $apply
      (array.new_fixed $chars 5 (i32.const 40) (i32.const 63) (i32.const 61)
        (i32.const 98) (i32.const 41)))))
    (if (i32.ne (array.len (local.get $parts)) (i32.const 2)) (then unreachable))
    (if (i32.ne (array.get_u $chars
          (struct.get $string 0 (array.get $strings (local.get $parts) (i32.const 0)))
          (i32.const 0)) (i32.const 0xd800)) (then unreachable))
    ;; A replacement character must not match the surrogate.
    (if (i32.ne (array.len (call $apply (array.new_fixed $chars 1 (i32.const 0xfffd))))
          (i32.const 1)) (then unreachable))
    ;; The legacy import reports malformed expressions with a null result.
    (if (i32.eqz (ref.is_null (call $apply (array.new_fixed $chars 1 (i32.const 40)))))
      (then unreachable))))
