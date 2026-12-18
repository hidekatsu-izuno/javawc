import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.lang.annotation.*;
import java.util.*;

public class ValidationLocaleProbe {
    @Target(ElementType.FIELD) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Check.class)
    public @interface Code {
        String message() default "{problem}";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
        int min() default 4;
    }
    public static class Check implements ConstraintValidator<Code,String> {
        public boolean isValid(String value, ConstraintValidatorContext ctx) {
            ctx.buildConstraintViolationWithTemplate("["+value+"] {problem} {unknown}").addConstraintViolation();
            return false;
        }
    }
    @Code String code = "value";
    @Size(min=2,message="{problem}") String shortCode = "";
    public static void main(String[] args) {
        Locale original = Locale.getDefault();
        try {
            for (Locale locale : new Locale[]{Locale.US, Locale.JAPAN, Locale.CANADA_FRENCH, Locale.FRANCE}) {
                Locale.setDefault(locale);
                try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
                    Locale.setDefault(Locale.GERMANY);
                    List<String> rows = new ArrayList<>();
                    for (var f : factory.getValidator().validate(new ValidationLocaleProbe()))
                        rows.add(f.getPropertyPath()+" "+f.getMessageTemplate()+" "+f.getMessage());
                    Collections.sort(rows);
                    for (String row : rows) System.out.println(row);
                }
            }
        } finally { Locale.setDefault(original); }
    }
}
