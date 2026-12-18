import jakarta.validation.*;
import jakarta.validation.constraintvalidation.*;
import java.lang.annotation.*;
import java.lang.reflect.Method;

public class ValidationTargetProbe {
    @Target({ElementType.METHOD, ElementType.CONSTRUCTOR})
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy={Parameters.class, Result.class})
    public @interface Check {
        String message() default "failed";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
        ConstraintTarget validationAppliesTo() default ConstraintTarget.IMPLICIT;
    }
    @SupportedValidationTarget(ValidationTarget.PARAMETERS)
    public static class Parameters implements ConstraintValidator<Check,Object[]> {
        public boolean isValid(Object[] value, ConstraintValidatorContext context) {
            return value.length == 2;
        }
    }
    public static class Result implements ConstraintValidator<Check,Object[]> {
        public boolean isValid(Object[] value, ConstraintValidatorContext context) {
            return value.length == 3;
        }
    }
    static class Service {
        @Check public void save(String text) {}
        @Check(message="load") public Object[] load() { throw new AssertionError(); }
        @Check(validationAppliesTo=ConstraintTarget.RETURN_VALUE)
        public Object[] read(String text) { throw new AssertionError(); }
        @Check(validationAppliesTo=ConstraintTarget.PARAMETERS)
        public Object[] write(String text) { throw new AssertionError(); }
    }
    static class Ambiguous {
        @Check public Object[] both(String text) { throw new AssertionError(); }
    }
    static class NoParameters {
        @Check(validationAppliesTo=ConstraintTarget.PARAMETERS)
        public Object[] read() { throw new AssertionError(); }
    }
    static class NoResult {
        @Check(validationAppliesTo=ConstraintTarget.RETURN_VALUE)
        public void write(String text) {}
    }
    public static void main(String[] args) throws Exception {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator v = factory.getValidator();
            var ev = v.forExecutables();
            Service bean = new Service();
            for (String name : new String[]{"save", "load", "read", "write"}) {
                boolean empty = name.equals("load");
                Method m = empty ? Service.class.getMethod(name) : Service.class.getMethod(name, String.class);
                for (var f : ev.validateParameters(bean, m, empty ? new Object[0] : new Object[]{"x"}))
                    System.out.println(f.getPropertyPath()+" "+f.getConstraintDescriptor().getValidationAppliesTo());
                if (!name.equals("save")) {
                    for (var f : ev.validateReturnValue(bean, m, new Object[2]))
                        System.out.println(f.getPropertyPath()+" "+f.getConstraintDescriptor().getValidationAppliesTo());
                    System.out.println(ev.validateReturnValue(bean, m, new Object[3]).size());
                }
            }
            for (Class<?> type : new Class<?>[]{Ambiguous.class, NoParameters.class, NoResult.class}) {
                try { System.out.println(v.getConstraintsForClass(type).isBeanConstrained()); }
                catch (ValidationException e) { System.out.println(e.getClass().getSimpleName()); }
            }
        }
    }
}
