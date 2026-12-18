import jakarta.validation.*;
import java.lang.annotation.*;
import java.math.*;
import java.util.*;

public class ValidationBigNumberProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Reject.class)
    public @interface Display {
        String message() default "${validatedValue + 2}|${validatedValue - 1}|${3 * validatedValue}|${validatedValue div 3}|${validatedValue mod 3}|${-validatedValue}|${validatedValue+0.25}|${validatedValue+0.1}|${validatedValue+1 == 3?'yes':'no'}|${validatedValue > 1?'big':'small'}";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Reject implements ConstraintValidator<Display,Object> {
        public boolean isValid(Object value, ConstraintValidatorContext ctx) {return false;}
    }
    public static class Row {
        @Display BigDecimal decimal;
        @Display BigInteger integer;
        @Display(message="${validatedValue.decimal+validatedValue.integer}|${validatedValue.decimal == validatedValue.integer?'same':'different'}|${formatter.format('%s', validatedValue.integer+1)}")
        Row self;
        public BigDecimal getDecimal() {return decimal;}
        public BigInteger getInteger() {return integer;}
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        try (var f=Validation.buildDefaultValidatorFactory()) {
            var v=f.getValidator();
            var row=new Row();
            row.self=row;
            for (String s : new String[]{"2.00","-7.50","123456789012345678901.25"}) {
                row.decimal=new BigDecimal(s);
                row.integer=row.decimal.toBigInteger();
                var rows=new ArrayList<String>();
                for(var violation:v.validate(row)) rows.add(violation.getPropertyPath()+"="+violation.getMessage());
                Collections.sort(rows);
                for(String line:rows) System.out.println(line);
            }
        }
    }
}
