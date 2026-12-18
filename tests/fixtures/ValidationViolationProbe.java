import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationViolationProbe {
    @NotNull(message="missing") Object item;
    @Positive(message="invalid") int count;

    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            Set<ConstraintViolation<?>> input = new LinkedHashSet<>();
            ConstraintViolation<?> first = validator.validateValue(ValidationViolationProbe.class, "item", null).iterator().next();
            ConstraintViolation<?> again = validator.validateValue(ValidationViolationProbe.class, "item", null).iterator().next();
            System.out.println(first.equals(again) && first.hashCode() == again.hashCode());
            System.out.println(first.getPropertyPath().equals(again.getPropertyPath()));
            input.add(first);
            System.out.println(input.add(again));
            input.add(null);
            input.addAll(validator.validateValue(ValidationViolationProbe.class, "count", -1));
            ConstraintViolationException generated = new ConstraintViolationException(input);
            ConstraintViolationException explicit = new ConstraintViolationException("explicit", input);
            input.clear();
            System.out.println(generated.getMessage());
            System.out.println(explicit.getMessage());
            System.out.println(generated.getConstraintViolations().size());
            generated.getConstraintViolations().clear();
            System.out.println(generated.getConstraintViolations().size());
            System.out.println(explicit.getConstraintViolations().size());
            System.out.println(new ConstraintViolationException(input).getMessage().isEmpty());
            System.out.println(new ConstraintViolationException(null).getMessage() == null);
            System.out.println(new ConstraintViolationException("ok", null).getConstraintViolations() == null);
            try { throw explicit; }
            catch (ValidationException e) { System.out.println(e == explicit); }
        }
    }
}
