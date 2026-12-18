import jakarta.validation.*;
import java.lang.annotation.*;
import java.util.Locale;

public class ValidationExpressionProbe {
    @Target(ElementType.TYPE) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Check.class)
    public @interface Order {
        String message() default "${validatedValue.ready && validatedValue.count >= min ? formatter.format('%s:%03d', validatedValue.label, validatedValue.count) : 'pending'}"
            +"|${empty validatedValue.label ? 'none' : validatedValue.label}"
            +"|${validatedValue.count == null ? 'unknown' : validatedValue.count gt min ? 'many' : 'few'}"
            +"|${validatedValue.ready or validatedValue.expensive ? 'yes' : 'no'}"
            +"|${formatter.format('%s/%s', validatedValue.label, validatedValue.count)}"
            +"|${validatedValue.count + min * 3}"
            +"|${(validatedValue.count - min) * -2}"
            +"|${validatedValue.count % 2}"
            +"|${min - 7 - 1}"
            +"|${validatedValue.ready ? validatedValue.count + 1 : -1}"
            +"|${validatedValue.label eq 'special' ? validatedValue.label : 'default'}";
        int min() default 2;
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Check implements ConstraintValidator<Order, Entry> {
        public boolean isValid(Entry value, ConstraintValidatorContext ctx) { return false; }
    }
    @Order
    public static class Entry {
        final boolean ready;
        final String label;
        final Integer count;
        String calls = "";
        Entry(boolean ready,String label,Integer count) { this.ready=ready; this.label=label; this.count=count; }
        public boolean isReady() { calls += "r"; return ready; }
        public Integer getCount() { calls += "c"; return count; }
        public String getLabel() { calls += "l"; return label; }
        public boolean isExpensive() { calls += "e"; return false; }
    }
    public static class NumberBean {
        @jakarta.validation.constraints.Max(value=0, message="${validatedValue + 1}|${validatedValue - value}|${validatedValue * 2}|${validatedValue % 3}")
        long number = Long.MAX_VALUE;
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            for (var violation : validator.validate(new NumberBean()))
                System.out.println(violation.getMessage());
            for (Entry entry : new Entry[]{new Entry(true,"special",3), new Entry(false,"",null),
                    new Entry(true,null,2), new Entry(false,"${validatedValue.label}",1)}) {
                for (var violation : validator.validate(entry))
                    System.out.println(violation.getMessage()+" "+entry.calls);
            }
        }
    }
}
