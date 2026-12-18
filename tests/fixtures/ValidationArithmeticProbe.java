import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.Locale;

public class ValidationArithmeticProbe {
    public static class Fields {
        @Max(value=0, message="${validatedValue / 2}|${validatedValue div 0}|${0 / 0}|${(validatedValue + 1) / 2 * 3}|${10 mod validatedValue}|${validatedValue % value}|${validatedValue + 2.5}|${2e-3 * validatedValue}")
        long positive = 3;

        @NotNull(message="${validatedValue / 2}|${1 / validatedValue}|${validatedValue % 3}|${3 % validatedValue}|${validatedValue + 1}")
        Long missing;

        @Positive(message="${validatedValue / 2}|${validatedValue + 2}|${validatedValue % 2}|${10 mod validatedValue}|${-validatedValue}|${validatedValue % 0}|${validatedValue * 0.5}|${validatedValue - 2.5}")
        double negative = -5.5;

        @Positive(message="${validatedValue / 0}|${1 / validatedValue}|${-validatedValue}|${validatedValue % 2}|${1.0 / -0.0}")
        float zero = -0.0f;
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            for (String property : new String[] {"positive","missing","negative","zero"}) {
                for (var violation : validator.validateProperty(new Fields(), property))
                    System.out.println(property+"="+violation.getMessage());
            }
        }
    }
}
