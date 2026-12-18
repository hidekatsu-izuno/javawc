import jakarta.validation.*;
import java.lang.annotation.*;
import java.util.Locale;

public class ValidationCalculationProbe {
    @Target(ElementType.TYPE) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Check.class)
    public @interface Invoice {
        String message() default "${validatedValue.units % 2 == 0 ? 'even' : 'odd'}"
            +"|${validatedValue.units != 0 && validatedValue.total / validatedValue.units >= min ? formatter.format('%.2f', validatedValue.total div validatedValue.units) : 'skip'}"
            +"|${formatter.format('%03d:%s', validatedValue.units * min, validatedValue.total / 2)}"
            +"|${(validatedValue.units + 2) gt (min * 2) ? 'many' : 'few'}"
            +"|${validatedValue.units == 0 ? 'none' : formatter.format('%d', 15 mod validatedValue.units)}";
        int min() default 2;
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Check implements ConstraintValidator<Invoice, Line> {
        public boolean isValid(Line line, ConstraintValidatorContext context) { return false; }
    }
    @Invoice
    public static class Line {
        final int units;
        String calls = "";
        Line(int units) { this.units = units; }
        public int getUnits() { calls += "u"; return units; }
        public double getTotal() { calls += "t"; return 7.5; }
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            for (int units : new int[] {0, 2, 3, 5}) {
                Line line = new Line(units);
                for (var violation : validator.validate(line))
                    System.out.println(violation.getMessage()+" "+line.calls);
            }
        }
    }
}
