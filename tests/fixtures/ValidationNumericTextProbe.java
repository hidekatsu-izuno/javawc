import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationNumericTextProbe {
    @Min(1) @Max(10) @Digits(integer=2, fraction=2)
    @DecimalMin(value="-1.5", inclusive=false) @DecimalMax("10.50")
    @Negative @Positive @PositiveOrZero @NegativeOrZero
    CharSequence value;

    public static void main(String[] args) {
        try (ValidatorFactory factory=Validation.buildDefaultValidatorFactory()) {
            Validator validator=factory.getValidator();
            ValidationNumericTextProbe form=new ValidationNumericTextProbe();
            for (CharSequence text : new CharSequence[]{null,""," ", "1a", "+", "NaN", "0", "-0.00",
                    "-1.50", "1.2", "10.50", "10.500", ".5", "1e2", "1e-3", "1.000",
                    "9999999999999999999999", new StringBuilder("2.5")}) {
                form.value=text;
                List<String> errors=new ArrayList<>();
                for (ConstraintViolation<?> v:validator.validate(form)) errors.add(v.getMessageTemplate());
                Collections.sort(errors);
                System.out.println("["+text+"] "+errors);
            }
        }
    }
}
