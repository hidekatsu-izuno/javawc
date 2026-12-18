import jakarta.validation.*;
import jakarta.validation.constraintvalidation.*;
import jakarta.validation.executable.*;
import jakarta.validation.valueextraction.*;
import jakarta.validation.constraints.Size;
import java.lang.annotation.*;
import java.util.Arrays;

@ValidateOnExecution
public class ValidationCustomProbe {
    @Documented
    @Constraint(validatedBy = PrefixValidator.class)
    @Size(min=1)
    @Size(max=10)
    @Target(ElementType.FIELD)
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Prefix {
        @OverridesAttribute(constraint=Size.class, name="min")
        @OverridesAttribute(constraint=Size.class, name="max", constraintIndex=1)
        int length() default 3;
        String value();
        String message() default "invalid prefix";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }

    @SupportedValidationTarget(ValidationTarget.ANNOTATED_ELEMENT)
    public static class PrefixValidator implements ConstraintValidator<Prefix, String> {
        private String prefix;
        public void initialize(Prefix rule) { prefix = rule.value(); }
        public boolean isValid(String text, ConstraintValidatorContext context) {
            return text == null || text.startsWith(prefix);
        }
    }

    @Prefix("AB-") String code;

    public static void main(String[] args) throws Exception {
        System.out.println(Arrays.toString(PrefixValidator.class.getAnnotation(SupportedValidationTarget.class).value()));
        System.out.println(Arrays.toString(ValidationCustomProbe.class.getAnnotation(ValidateOnExecution.class).type()));
        System.out.println(Arrays.toString(ConstraintTarget.values()) + " " + Arrays.toString(ExecutableType.values()));
        for (OverridesAttribute override : Prefix.class.getDeclaredMethod("length").getAnnotationsByType(OverridesAttribute.class)) {
            System.out.println(override.constraint().getName() + " " + override.name() + " " + override.constraintIndex());
        }
        System.out.println(ExtractedValue.class.getDeclaredMethod("type").getDefaultValue() == void.class);
        System.out.println(ValueExtractor.class.isInterface() + " " + ValueExtractor.ValueReceiver.class.isInterface());
        Prefix rule = ValidationCustomProbe.class.getDeclaredField("code").getAnnotation(Prefix.class);
        System.out.println(Arrays.toString(rule.annotationType().getAnnotation(Constraint.class).validatedBy()));
        ConstraintValidator<Prefix, String> check = new PrefixValidator();
        check.initialize(rule);
        System.out.println(check.isValid("AB-42", null) + " " + check.isValid("42", null)
            + " " + check.isValid(null, null));
        ConstraintValidator<Prefix, String> fallback = (value, context) -> value != null;
        fallback.initialize(rule);
        System.out.println(fallback.isValid(null, null));
        System.out.println(ClockProvider.class.isInterface() + " " + ConstraintValidatorFactory.class.isInterface()
            + " " + ConstraintValidatorContext.ConstraintViolationBuilder.class.isInterface());
    }
}
