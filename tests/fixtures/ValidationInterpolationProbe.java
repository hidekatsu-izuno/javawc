import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationInterpolationProbe {
    @Size(min=4, max=9, message="size ${validatedValue} ${min} {max} ${ min } ${min > 1 ? 'many' : 'one'}")
    String size = "a";
    @NotNull(message="null [${validatedValue}] ${validatedValue == null ? 'missing' : 'given'}")
    String omitted;
    @DecimalMin(value="4.5", inclusive=false, message="gt ${inclusive == true ? 'or equal' : ''} {value} got ${validatedValue}")
    double price = 3.5;
    @Min(value=2,message="value ${validatedValue} ${validatedValue > 0 ? 'positive' : 'other'} {value}")
    int number = 1;
    @Size(min=3,message="\\{min\\} {min} \\$${validatedValue} \\${validatedValue} ${validatedValue} ${unknown}")
    String escape = "$1";
    @NotBlank(message="twice ${validatedValue}|${validatedValue}")
    String blank = " ";
    @Size(min=99,message="literal ${validatedValue} {min}")
    String literal = "${validatedValue}{min}";
    @Max(value=0,message="check ${validatedValue gt value} ${validatedValue le 0} ${validatedValue != null} ${value == 0} ${validatedValue > value ? 'over: limit' : 'ok'}")
    long check = Long.MAX_VALUE;
    @NotNull(message="absent ${validatedValue == null} ${validatedValue ne null}")
    Integer absent;
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            List<String> rows = new ArrayList<>();
            for (var failure : factory.getValidator().validate(new ValidationInterpolationProbe()))
                rows.add(failure.getPropertyPath()+"/"+failure.getMessage());
            Collections.sort(rows);
            for (String row : rows) System.out.println(row);
        }
    }
}
