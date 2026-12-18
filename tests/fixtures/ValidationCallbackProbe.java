import jakarta.validation.*;
import java.lang.annotation.*;

public class ValidationCallbackProbe {
    @Target(ElementType.FIELD) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Check.class)
    public @interface Rule {
        String message() default "failed";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
        boolean broken() default false;
    }
    public static class Check implements ConstraintValidator<Rule,String> {
        public void initialize(Rule rule) {
            if (rule.broken()) throw new IllegalStateException("init");
        }
        public boolean isValid(String input, ConstraintValidatorContext ctx) {
            if ("declaration".equals(input)) throw new ConstraintDeclarationException("invalid");
            if ("validation".equals(input)) throw new ValidationException("nested");
            if ("error".equals(input)) throw new AssertionError();
            if ("ok".equals(input)) return true;
            throw new IllegalArgumentException("value");
        }
    }
    static class BadInit { @Rule(broken=true) String value; }
    @Rule String value;
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator v = factory.getValidator();
            ValidationCallbackProbe bean = new ValidationCallbackProbe();
            for (String value : new String[]{"init","declaration","validation","error","other","ok","init"}) {
                bean.value = value;
                try {
                    System.out.println(v.validate(value.equals("init") ? new BadInit() : bean).size());
                } catch (Throwable failure) {
                    while (failure != null) {
                        System.out.println(failure.getClass().getSimpleName()+" "+failure.getMessage());
                        failure = failure.getCause();
                    }
                }
            }
        }
    }
}
