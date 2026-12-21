import jakarta.validation.*;
import java.lang.annotation.*;
import java.math.*;
import java.util.*;

public class ValidationDynamicNumberProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Reject.class)
    public @interface Display {
        String message() default "${validatedValue + 2}|${validatedValue - 1}|${3 * validatedValue}"
            + "|${validatedValue div 3}|${validatedValue mod 3}|${-validatedValue}"
            + "|${(validatedValue + 1) * 2}|${validatedValue + 0.25}"
            + "|${validatedValue + 1 == 3 ? 'yes':'no'}|${validatedValue > 1 ? 'big':'small'}"
            + "|${formatter.format('%s',validatedValue+1)}";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Reject implements ConstraintValidator<Display,Object> {
        public boolean isValid(Object value, ConstraintValidatorContext ctx) { return false; }
    }
    @Display(message="${validatedValue.left + validatedValue.right}|${validatedValue.left <= validatedValue.right}"
        + "|${validatedValue.left == validatedValue.right}|${validatedValue.left + 0 > validatedValue.right}")
    public static class Row {
        @Display Number value;
        @Display Object other;
        @Display(message="${validatedValue + 1}|${-validatedValue}|${validatedValue * 0.25}")
        String text;
        String calls = "";
        public Number getLeft() { calls += "L"; return value; }
        public Object getRight() { calls += "R"; return other; }
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        try (var factory = Validation.buildDefaultValidatorFactory()) {
            var validator = factory.getValidator();
            for (Number n : new Number[]{null, (byte)2, (short)-3, 2, Long.MAX_VALUE, 2.5f, -7.25,
                    new BigDecimal("2.00"), new BigInteger("123456789012345678901")}) {
                Row row = new Row();
                row.value = n;
                row.other = n instanceof BigInteger ? 0.25 : (Object)2;
                row.text = n == null ? null : n instanceof Float ? "2.5e1" : "-4";
                var lines = new ArrayList<String>();
                for (var v : validator.validate(row)) lines.add(v.getPropertyPath()+"="+v.getMessage());
                Collections.sort(lines);
                System.out.println(n+" "+lines+" "+row.calls);
            }
        }
    }
}
