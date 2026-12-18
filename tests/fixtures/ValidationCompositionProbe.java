import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.lang.annotation.*;
import java.util.*;

public class ValidationCompositionProbe {
    interface Later {}

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.FIELD, ElementType.TYPE_USE, ElementType.ANNOTATION_TYPE})
    @Constraint(validatedBy={})
    @NotBlank(message="empty")
    @Size(min=2, max=7, message="length {min}..{max}")
    @Pattern(regexp="[A-Z]+", message="letters")
    @Pattern(regexp="A.*", message="start")
    public @interface Code {
        @OverridesAttribute(constraint=Size.class)
        int min() default 3;
        @OverridesAttribute(constraint=Size.class, name="max")
        int limit() default 6;
        @OverridesAttribute(constraint=Pattern.class, name="regexp", constraintIndex=1)
        String prefix() default "B.*";
        String message() default "bad code";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.FIELD, ElementType.TYPE_USE})
    @Constraint(validatedBy={})
    @ReportAsSingleViolation
    @Code
    public @interface Fixed {
        @OverridesAttribute(constraint=Code.class, name="min")
        @OverridesAttribute(constraint=Code.class, name="limit")
        int length() default 4;
        String message() default "expected {length}";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.FIELD)
    @Constraint(validatedBy=Ends.class)
    @NotBlank(message="blank")
    public @interface End {
        String message() default "bad ending";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Ends implements ConstraintValidator<End,String> {
        public boolean isValid(String s, ConstraintValidatorContext ctx) {
            return s != null && s.endsWith("Z");
        }
    }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.FIELD)
    @Constraint(validatedBy={})
    @Size
    public @interface Invalid {
        @OverridesAttribute(constraint=Size.class, name="min")
        String limit() default "two";
        String message() default "invalid";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    static class InvalidBean { @Invalid String value = ""; }

    @Code String plain = "";
    @Code(min=4,limit=8,prefix="Z.*",groups=Later.class) String grouped = "BB";
    @Fixed(length=5) String single = "";
    List<@Fixed String> list = Arrays.asList("BCCC", "A", "B123", "BCCCZ");
    @End String both = "";

    static void show(Set<ConstraintViolation<ValidationCompositionProbe>> violations) {
        List<String> result = new ArrayList<>();
        for (ConstraintViolation<?> v : violations)
            result.add(v.getPropertyPath() + " " + v.getMessageTemplate() + " " + v.getMessage());
        Collections.sort(result);
        System.out.println(result);
    }
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            try { validator.validate(new InvalidBean()); }
            catch (ConstraintDefinitionException ex) { System.out.println("type mismatch"); }
            ValidationCompositionProbe bean = new ValidationCompositionProbe();
            show(validator.validate(bean));
            show(validator.validate(bean, Later.class));
            for (String value : new String[]{"ABC", "BBB", "BBBBB", "BBBBBBB", null}) {
                show(validator.validateValue(ValidationCompositionProbe.class, "plain", value));
                show(validator.validateValue(ValidationCompositionProbe.class, "single", value));
            }
        }
    }
}
