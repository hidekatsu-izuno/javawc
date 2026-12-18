package example;
import jakarta.validation.*;
import jakarta.validation.constraints.Size;
import jakarta.validation.metadata.ConstraintDescriptor;
import java.lang.annotation.*;
import java.util.*;

public class ValidationMappingDefinitionProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=OldCode.class)
    public @interface Code {
        String message() default "code";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=General.class)
    public @interface Allowed {
        String message() default "allowed";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    @Code @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy={})
    public @interface Composite {
        String message() default "composite";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class OldCode implements ConstraintValidator<Code,String> {
        public boolean isValid(String s, ConstraintValidatorContext ctx) {return "old".equals(s);}
    }
    public static class NewCode implements ConstraintValidator<Code,String> {
        public boolean isValid(String s, ConstraintValidatorContext ctx) {return "new".equals(s);}
    }
    public static class General implements ConstraintValidator<Allowed,Object> {
        public boolean isValid(Object s, ConstraintValidatorContext ctx) {return false;}
    }
    public static class Text implements ConstraintValidator<Allowed,String> {
        public boolean isValid(String s, ConstraintValidatorContext ctx) {return true;}
    }
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=First.class)
    public @interface Clash {
        String message() default "clash";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class First implements ConstraintValidator<Clash,String> {
        public boolean isValid(String s, ConstraintValidatorContext ctx) {return true;}
    }
    public static class Second implements ConstraintValidator<Clash,String> {
        public boolean isValid(String s, ConstraintValidatorContext ctx) {return false;}
    }
    public static class Conflicting { @Clash String value = "x"; }
    public static class Exact implements ConstraintValidator<Size,String> {
        int limit;
        public void initialize(Size size) { limit = size.min(); }
        public boolean isValid(String s, ConstraintValidatorContext ctx) {return s.length()==limit;}
    }
    public static class Row {
        @Size(min=2,message="length {min}") String label = "abc";
        @Code String code = "old";
        @Allowed String text = "ok";
        @Allowed Integer number = 1;
        @Composite String composed = "new";
        public @Code String copy(@Code String value) {throw new AssertionError();}
    }
    static String names(ConstraintDescriptor<?> d) {
        var list = new ArrayList<String>();
        for (var type : d.getConstraintValidatorClasses()) list.add(type.getSimpleName());
        return list.toString();
    }
    static void report(Set<? extends ConstraintViolation<?>> failures) {
        var rows = new ArrayList<String>();
        for (var v : failures) rows.add(v.getPropertyPath()+" "+names(v.getConstraintDescriptor()));
        Collections.sort(rows);
        System.out.println(rows);
    }
    static void check(Validator v) throws Exception {
        var info = v.getConstraintsForClass(Row.class);
        var prop = info.getConstraintsForProperty("composed");
        var d = prop.getConstraintDescriptors().iterator().next();
        System.out.println(names(d.getComposingConstraints().iterator().next()));
        var m = info.getConstraintsForMethod("copy",String.class);
        System.out.println(names(m.getReturnValueDescriptor().getConstraintDescriptors().iterator().next()));
        try { report(v.validate(new Conflicting())); }
        catch (UnexpectedTypeException e) { System.out.println(e.getClass().getSimpleName()); }
        var row = new Row();
        report(v.validate(row));
        for (var failure : v.validateProperty(row,"label")) System.out.println(failure.getMessage());
        var method = Row.class.getMethod("copy",String.class);
        report(v.forExecutables().validateParameters(row,method,new Object[]{"new"}));
        report(v.forExecutables().validateReturnValue(row,method,"old"));
    }
    public static void main(String[] args) throws Exception {
        try (var f=Validation.buildDefaultValidatorFactory();
             var g=Validation.byDefaultProvider().configure().ignoreXmlConfiguration().buildValidatorFactory()) {
            check(f.getValidator());
            check(g.getValidator());
            check(f.usingContext().getValidator());
        }
    }
}
