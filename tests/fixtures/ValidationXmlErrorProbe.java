import jakarta.validation.*;
import jakarta.validation.constraints.*;

public class ValidationXmlErrorProbe {
    @NotNull String value;
    public static void main(String[] args) {
        var c=Validation.byDefaultProvider().configure();
        try {c.getBootstrapConfiguration(); System.out.println("metadata accepted");}
        catch(ValidationException ex){System.out.println(ex.getClass().getSimpleName());}
        try(var f=Validation.buildDefaultValidatorFactory()) {System.out.println("factory accepted");}
        catch(ValidationException ex){System.out.println(ex.getClass().getSimpleName());}
        try(var f=c.ignoreXmlConfiguration().buildValidatorFactory()){
            System.out.println(f.getValidator().validate(new ValidationXmlErrorProbe()).size());
        }
    }
}
