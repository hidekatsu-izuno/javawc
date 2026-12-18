import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.Locale;

public class ValidationDelegateProbe {
    static class Delegate implements MessageInterpolator {
        final MessageInterpolator base;
        Delegate(MessageInterpolator base) {this.base=base;}
        public String interpolate(String template,Context context) {
            String text=base.interpolate(template,context);
            if (template.equals("{short}"))
                text+=" / "+base.interpolate(template,context,Locale.FRANCE);
            return "["+text+"]";
        }
        public String interpolate(String template,Context context,Locale locale) {throw new AssertionError();}
    }
    public static class Child {
        static int reads;
        public String getTitle() {reads++; return "child";}
    }
    static class Form {
        @Size(min=3,message="{short}") String value="x";
        @NotNull String missing;
        @Null(message="${validatedValue.title}") Child child=new Child();
        public void set(@Size(min=4,max=9) String value) {}
    }
    static void check(Validator v) throws Exception {
        Form form = new Form();
        for (String property : new String[]{"value","missing","child"}) {
            for (var violation : v.validateProperty(form,property))
                System.out.println(violation.getMessage()+"|"+violation.getMessageTemplate());
        }
        for(var violation : v.forExecutables().validateParameters(form, Form.class.getMethod("set", String.class),new Object[]{"z"}))
            System.out.println(violation.getMessage());
    }
    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        var config=Validation.byDefaultProvider().configure();
        var base=config.getDefaultMessageInterpolator();
        System.out.println(base==config.getDefaultMessageInterpolator());
        try (var f=config.buildValidatorFactory()) {
            System.out.println(base==f.getMessageInterpolator());
            Locale.setDefault(Locale.FRANCE);
            check(f.getValidator());
            check(f.usingContext().messageInterpolator(new Delegate(base)).getValidator());
            check(f.usingContext().messageInterpolator(base).getValidator());
            System.out.println(Child.reads);
        }
    }
}
