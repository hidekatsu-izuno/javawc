package example;
import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationMappingProbe {
    public interface Later {}
    public static class Plain {
        String code="X";
        long amount=4;
        public String getName(){return "";}
    }
    public static class Child {
        @NotNull String missing;
    }
    public static class Mixed {
        @NotNull String omitted;
        @NotNull String retained;
        @Size(min=10) String value="x";
        Child child=new Child();
    }
    static void report(Set<? extends ConstraintViolation<?>> failures) {
        var rows=new ArrayList<String>();
        for(var failure:failures){
            var d=failure.getConstraintDescriptor();
            rows.add(failure.getPropertyPath()+" "+d.getAnnotation().annotationType().getSimpleName()
                +" "+failure.getMessage()+" "+d.getAttributes().get("min"));
        }
        Collections.sort(rows);
        System.out.println(rows);
    }
    static void check(Validator v) throws Exception {
        var descriptor = v.getConstraintsForClass(Plain.class).getConstraintsForMethod("getName");
        System.out.println(descriptor != null && descriptor.hasConstrainedReturnValue());
        System.out.println(v.getConstraintsForClass(Plain.class).getConstrainedProperties().size());
        System.out.println(v.getConstraintsForClass(Mixed.class).getConstrainedProperties().size());
        report(v.validate(new Plain()));
        report(v.validate(new Plain(),Later.class));
        report(v.validate(new Mixed()));
        report(v.validateProperty(new Mixed(),"value"));
        report(v.validateValue(Mixed.class,"value","xx"));
    }
    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        var c=Validation.byDefaultProvider().configure();
        System.out.println(c.getBootstrapConfiguration().getConstraintMappingResourcePaths());
        try(var f=c.buildValidatorFactory();var g=Validation.byDefaultProvider().configure().ignoreXmlConfiguration().buildValidatorFactory()){
            check(f.getValidator());
            check(g.getValidator());
            check(f.usingContext().getValidator());
        }
    }
}
