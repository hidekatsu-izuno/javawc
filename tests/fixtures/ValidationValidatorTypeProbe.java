import jakarta.validation.*;
import java.lang.annotation.*;
import java.util.*;

public class ValidationValidatorTypeProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy={StringCheck.class,NumberCheck.class,ArrayCheck.class,Other.class})
    public @interface Check {
        String message() default "rejected";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    interface Rule<V,A extends Annotation> extends ConstraintValidator<A,V> {}
    static abstract class Base<A extends Annotation,T> implements Rule<T,A> {
        public boolean isValid(T value, ConstraintValidatorContext c) {return false;}
    }
    static abstract class Middle<T> extends Base<Check,T> {}
    public static class StringCheck extends Middle<String> {}
    public static class NumberCheck extends Middle<Number> {}
    static abstract class ArraysOf<T> extends Middle<T[]> {}
    public static class ArrayCheck extends ArraysOf<String> {}
    public static class Other implements ConstraintValidator<Check,Object> {
        public boolean isValid(Object value, ConstraintValidatorContext c) {return true;}
        public boolean isValid(String value, ConstraintValidatorContext c) {throw new AssertionError();}
    }
    public static class Row {
        @Check String name = "a";
        @Check Number price = 1;
        @Check String[] codes = {"a"};
        @Check int count = 0;
        @Check Object erased = "a";
        @Check List<String> list = List.of();
        public @Check String copy(@Check String value) {throw new AssertionError();}
    }
    static void report(Set<? extends ConstraintViolation<?>> failures) {
        var paths = new ArrayList<String>();
        for (var v : failures) paths.add(v.getPropertyPath().toString());
        Collections.sort(paths);
        System.out.println(paths);
    }
    public static void main(String[] args) throws Exception {
        try (var f = Validation.buildDefaultValidatorFactory()) {
            var v = f.getValidator();
            var row = new Row();
            report(v.validate(row));
            report(v.validateValue(Row.class,"name","value"));
            var m = Row.class.getMethod("copy",String.class);
            report(v.forExecutables().validateParameters(row,m,new Object[]{"x"}));
            report(v.forExecutables().validateReturnValue(row,m,"x"));
        }
    }
}
