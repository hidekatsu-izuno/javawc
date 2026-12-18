import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.lang.annotation.*;
import java.util.Locale;

public class ValidationInterpolatorProbe {
    static class Prefix implements MessageInterpolator {
        final String prefix;
        Prefix(String prefix) {this.prefix=prefix;}
        public String interpolate(String template,Context ctx) {
            var descriptor=ctx.getConstraintDescriptor();
            boolean unsupported=false;
            try { ctx.unwrap(String.class); }
            catch (ValidationException ex) { unsupported=true; }
            return prefix+":"+template+":"+descriptor.getAnnotation().annotationType().getSimpleName()
              +":"+descriptor.getAttributes().get("min")+":"+ctx.getValidatedValue()+":"+unsupported;
        }
        public String interpolate(String template,Context context,Locale locale) {throw new AssertionError();}
    }
    @Target(ElementType.FIELD) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Check.class)
    public @interface Rule {
        String message() default "base";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Check implements ConstraintValidator<Rule,String> {
        public boolean isValid(String value, ConstraintValidatorContext c) {
            c.disableDefaultConstraintViolation();
            c.buildConstraintViolationWithTemplate("runtime-"+value).addConstraintViolation();
            return false;
        }
    }
    static class Child {
        static int reads;
        public String getTitle() {reads++; return "child";}
        public String toString() {return "object";}
    }
    static class Form {
        @Size(min=3,message="too short {min}") String value="x";
        @NotNull String missing;
        @Rule String custom="y";
        @Null(message="${validatedValue.title}") Child child=new Child();
        public void set(@Size(min=4) String value) {}
    }
    static void check(Validator v) throws Exception {
        Form form = new Form();
        for (String property : new String[]{"value","missing","custom","child"}) {
            for (var violation : v.validateProperty(form,property))
                System.out.println(violation.getMessage()+"|"+violation.getMessageTemplate());
        }
        for(var violation : v.forExecutables().validateParameters(form, Form.class.getMethod("set", String.class),new Object[]{"z"}))
            System.out.println(violation.getMessage());
    }
    static class Broken extends Prefix {
        Broken(){super("x");}
        public String interpolate(String template,Context c) {
            if (template.equals("too short {min}")) throw new IllegalStateException("broken");
            throw new ValidationException("explicit");
        }
    }
    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        var config=Validation.byDefaultProvider().configure();
        var a=new Prefix("factory");
        System.out.println(config.messageInterpolator(a)==config);
        try (var f=config.buildValidatorFactory()) {
            System.out.println(f.getMessageInterpolator()==a);
            var ctx=f.usingContext();
            var local=ctx.messageInterpolator(new Prefix("context")).getValidator();
            check(ctx.messageInterpolator(null).getValidator());
            check(local);
            check(f.getValidator());
            System.out.println(Child.reads);
            var broken=ctx.messageInterpolator(new Broken()).getValidator();
            for(String p:new String[]{"value","missing"}) {
                try { broken.validateProperty(new Form(),p); }
                catch (RuntimeException ex) {System.out.println(ex.getClass().getSimpleName()+":"+ex.getMessage()+":"+(ex.getCause()==null?"-":ex.getCause().getMessage()));}
            }
        }
    }
}
