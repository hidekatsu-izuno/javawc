package example;
import jakarta.validation.*;
import java.lang.annotation.*;

public class ValidationMappingCustomProbe {
    public interface Important extends Payload {}
    public enum Mode {STRICT, RELAXED}
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Detail { String prefix(); }
    @Target(ElementType.TYPE) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy = Check.class)
    public @interface Rule {
        String message() default "unexpected";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
        int limit();
        Mode mode();
        Detail[] details();
    }
    public static class Row {
        String value = "CD";
    }
    public static class Check implements ConstraintValidator<Rule,Row> {
        private Rule rule;
        public void initialize(Rule rule) { this.rule = rule; }
        public boolean isValid(Row row, ConstraintValidatorContext ctx) {
            if (rule.mode() == Mode.RELAXED) return true;
            for (Detail detail : rule.details()) {
                if (row.value.startsWith(detail.prefix()) && row.value.length() >= rule.limit()) return true;
            }
            return false;
        }
    }
    static void check(Validator validator) {
        var row = new Row();
        var info = validator.getConstraintsForClass(Row.class);
        System.out.println(info.isBeanConstrained()+" "+info.getConstraintDescriptors().size());
        for (var failure : validator.validate(row)) {
            System.out.println(failure.getMessage()+" "+failure.getConstraintDescriptor().getPayload().contains(Important.class));
        }
        row.value = "CD12";
        System.out.println(validator.validate(row).size());
    }
    public static void main(String[] args) {
        try (var f=Validation.buildDefaultValidatorFactory();
             var g=Validation.byDefaultProvider().configure().ignoreXmlConfiguration().buildValidatorFactory()) {
            check(f.getValidator());
            check(g.getValidator());
        }
    }
}
