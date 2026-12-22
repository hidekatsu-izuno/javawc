import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.groups.Default;
import java.util.*;

public class ValidationDefaultSequenceProbe {
    interface Syntax {}
    interface Final {}
    interface Other {}
    @GroupSequence({Syntax.class,Final.class})
    interface Later {}
    @GroupSequence({Syntax.class,Form.class,Final.class})
    static class Form {
        @NotNull(groups=Syntax.class) String first;
        @NotNull String second;
        @NotNull(groups=Final.class) String last;
        @NotNull(groups=Other.class) String independent;
        @Valid Child child = new Child();
        public void check(@NotNull(groups=Syntax.class) Object first,
                          @NotNull Object second,
                          @NotNull(groups=Final.class) Object last) {
            throw new AssertionError();
        }
    }
    static class Child {
        @NotNull String name;
        @NotNull(groups=Final.class) String other;
    }
    @GroupSequence({Nested.class,Later.class})
    static class Nested {
        @NotNull(groups=Syntax.class) Object syntax;
        @NotNull(groups=Final.class) Object last;
    }
    @GroupSequence({Syntax.class})
    static class Missing {
        @NotNull String first;
    }
    static void show(Set<? extends ConstraintViolation<?>> failures) {
        List<String> paths = new ArrayList<>();
        for (ConstraintViolation<?> violation : failures)
            paths.add(violation.getPropertyPath().toString());
        Collections.sort(paths);
        System.out.println(paths);
    }
    public static void main(String[] args) throws Exception {
        try (ValidatorFactory f = Validation.buildDefaultValidatorFactory()) {
            Validator v=f.getValidator();
            Form form=new Form();
            show(v.validate(form));
            show(v.validate(form,Default.class));
            show(v.validate(form,Final.class));
            show(v.validateProperty(form,"second"));
            show(v.validateValue(Form.class,"last",null));
            Class<?>[] mixed = {Final.class, Default.class};
            show(v.validate(form, mixed));
            show(v.validate(form, Default.class, Final.class));
            show(v.validate(form, Default.class, Default.class));
            show(v.validate(form, Final.class, Default.class, Default.class));
            show(v.validate(form, Final.class, Default.class, Other.class));
            show(v.validate(form, Other.class, Final.class));
            show(v.validateProperty(form, "first", mixed));
            show(v.validateValue(Form.class, "first", null, mixed));
            var check = Form.class.getMethod("check", Object.class, Object.class, Object.class);
            show(v.forExecutables().validateParameters(form, check, new Object[3], mixed));
            form.first="ok";
            show(v.validate(form, mixed));
            show(v.validate(form));
            form.second="ok";
            show(v.validate(form, mixed));
            show(v.validate(form));
            form.child.name="ok";
            show(v.validate(form, Default.class));
            Nested nested=new Nested();
            show(v.validate(nested));
            nested.syntax="ok";
            show(v.validate(nested));
            try { v.validate(new Missing()); }
            catch (GroupDefinitionException e) { System.out.println("missing class"); }
        }
    }
}
