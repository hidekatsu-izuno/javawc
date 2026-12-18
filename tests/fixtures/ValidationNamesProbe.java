import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.constraintvalidation.*;
import java.lang.annotation.*;
import java.lang.reflect.*;
import java.util.*;

public class ValidationNamesProbe {
    static class Names implements ParameterNameProvider {
        final String prefix;
        Names(String prefix) { this.prefix = prefix; }
        public List<String> getParameterNames(Method m) {
            return names(m.getName(), m.getParameterCount());
        }
        public List<String> getParameterNames(Constructor<?> c) {
            return names("ctor", c.getParameterCount());
        }
        List<String> names(String member, int count) {
            List<String> names = new ArrayList<>();
            for (int i=0; i<count; i++) names.add(prefix+"_"+member+"_"+i);
            return names;
        }
    }
    @Target(ElementType.METHOD) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=PairCheck.class)
    public @interface Pair {
        String message() default "pair";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    @SupportedValidationTarget(ValidationTarget.PARAMETERS)
    public static class PairCheck implements ConstraintValidator<Pair,Object[]> {
        public boolean isValid(Object[] values, ConstraintValidatorContext ctx) {
            ctx.disableDefaultConstraintViolation();
            ctx.buildConstraintViolationWithTemplate("second").addParameterNode(1).addConstraintViolation();
            return false;
        }
    }
    static class Child { @NotNull String title; }
    public static class Form {
        public Form(@Min(1) int count) {}
        public void update(@NotNull String text, @Valid Child child, List<@NotNull String> codes) {}
        @Pair public void range(int low, int high) {}
    }
    static void show(Validator v) throws Exception {
        var info = v.getConstraintsForClass(Form.class);
        var ctor = Form.class.getConstructor(int.class);
        var method = Form.class.getMethod("update",String.class,Child.class,List.class);
        var range = Form.class.getMethod("range",int.class,int.class);
        System.out.println(info.getConstraintsForConstructor(int.class).getParameterDescriptors().get(0).getName());
        for (var parameter : info.getConstraintsForMethod("update",method.getParameterTypes()).getParameterDescriptors())
            System.out.println(parameter.getIndex()+"="+parameter.getName());
        var exec = v.forExecutables();
        Form form = new Form(5);
        List<String> paths = new ArrayList<>();
        for (var x : exec.validateConstructorParameters(ctor,new Object[]{0})) paths.add(x.getPropertyPath().toString());
        for (var x : exec.validateParameters(form,method,new Object[]{null,new Child(),Arrays.asList("ok",null)}))
            paths.add(x.getPropertyPath().toString());
        for (var x : exec.validateParameters(form,range,new Object[]{2,1})) paths.add(x.getPropertyPath().toString());
        Collections.sort(paths);
        for (var path : paths) System.out.println(path);
    }
    public static void main(String[] args) throws Exception {
        var config = Validation.byDefaultProvider().configure();
        Names names = new Names("factory");
        System.out.println(config.parameterNameProvider(names)==config);
        try (var f=config.buildValidatorFactory()) {
            System.out.println(f.getParameterNameProvider()==names);
            var ctx=f.usingContext();
            var own=ctx.parameterNameProvider(new Names("local")).getValidator();
            show(ctx.parameterNameProvider(null).getValidator());
            show(own);
            show(f.getValidator());
        }
    }
}
