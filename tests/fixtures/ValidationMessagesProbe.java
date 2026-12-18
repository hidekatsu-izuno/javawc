import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationMessagesProbe {
    @Size(min=3,max=9,message="{name.length}") String name="a";
    @NotNull String required;
    @NotBlank(message="({unknown}) {min} {field} {field}") String value="";
    public static void main(String[] args) {
        try (ValidatorFactory factory=Validation.buildDefaultValidatorFactory()) {
            List<String> results=new ArrayList<>();
            for (ConstraintViolation<?> v:factory.getValidator().validate(new ValidationMessagesProbe()))
                results.add(v.getPropertyPath()+" "+v.getMessageTemplate()+" "+v.getMessage());
            Collections.sort(results);
            for (String result:results) System.out.println(result);
        }
    }
}
