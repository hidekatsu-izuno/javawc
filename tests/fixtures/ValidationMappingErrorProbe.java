package example;
import jakarta.validation.*;
import jakarta.validation.constraints.NotNull;

public class ValidationMappingErrorProbe {
    @NotNull String value;
    public static void main(String[] args) {
        var c = Validation.byDefaultProvider().configure();
        System.out.println(c.getBootstrapConfiguration().getConstraintMappingResourcePaths());
        try (var f = Validation.buildDefaultValidatorFactory()) {
            System.out.println("factory accepted");
        } catch (ValidationException ex) {
            System.out.println(ex.getClass().getSimpleName());
        }
        try (var f = c.ignoreXmlConfiguration().buildValidatorFactory()) {
            System.out.println(f.getValidator().validate(new ValidationMappingErrorProbe()).size());
        }
    }
}
