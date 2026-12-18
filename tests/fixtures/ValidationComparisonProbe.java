import jakarta.validation.*;
import java.lang.annotation.*;

public class ValidationComparisonProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Reject.class)
    public @interface Display {
        String message() default "${validatedValue.left == validatedValue.right ? 'eq':'ne'}"
            + "|${validatedValue.left <= validatedValue.right ? 'le':'gt'}"
            + "|${validatedValue.left != validatedValue.right + 0 ? 'ne':'eq'}"
            + "|${validatedValue.left + 0 > validatedValue.right ? 'gt':'le'}"
            + "|${validatedValue.first < validatedValue.last ? 'lt':'ge'}"
            + "|${validatedValue.first == validatedValue.last ? 'eq':'ne'}";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Reject implements ConstraintValidator<Display,Object> {
        public boolean isValid(Object value, ConstraintValidatorContext ctx) {return false;}
    }
    @Display
    public static class Pair {
        Integer left, right;
        String calls = "";
        public Integer getLeft() {calls+="L"; return left;}
        public Integer getRight() {calls+="R"; return right;}
        public String getFirst() {return left == null ? null : left.toString();}
        public String getLast() {return right == null ? null : right.toString();}
    }
    public static void main(String[] args) {
        try (var f=Validation.buildDefaultValidatorFactory()) {
            var v=f.getValidator();
            Integer[] values={null,0,2,10};
            for (Integer a:values) for (Integer b:values) {
                Pair pair=new Pair();
                pair.left=a;
                pair.right=b;
                for (var violation:v.validate(pair))
                    System.out.println(a+"/"+b+" "+violation.getMessage()+" "+pair.calls);
            }
        }
    }
}
