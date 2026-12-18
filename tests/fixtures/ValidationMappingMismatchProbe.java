package example;
import jakarta.validation.*;
import jakarta.validation.constraints.*;

public class ValidationMappingMismatchProbe {
    public static class Wrong implements ConstraintValidator<Size,String> {
        public boolean isValid(String value, ConstraintValidatorContext c) {throw new AssertionError();}
    }
    @NotBlank String value = "";
    public static void main(String[] args) {
        try (var f = Validation.buildDefaultValidatorFactory()) {
            System.out.println("accepted");
        } catch (ValidationException ex) {
            System.out.println(ex.getClass().getSimpleName());
        }
        try (var g = Validation.byDefaultProvider().configure().ignoreXmlConfiguration().buildValidatorFactory()) {
            System.out.println(g.getValidator().validate(new ValidationMappingMismatchProbe()).size());
        }
    }
}
