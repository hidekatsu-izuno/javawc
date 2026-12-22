import jakarta.validation.*;
import jakarta.validation.constraints.NotNull;
import jakarta.validation.groups.Default;
import java.util.*;

public class ValidationIndependentGroupsProbe {
    interface A {}
    interface B {}
    interface C {}
    interface D {}
    interface Plain {}
    @GroupSequence({A.class, B.class}) interface First {}
    @GroupSequence({C.class, D.class}) interface Second {}
    @GroupSequence({First.class}) interface Nested {}
    @GroupSequence({Cycle.class}) interface Cycle {}

    static class Child {
        @NotNull(groups=B.class) String childB;
        @NotNull(groups=C.class) String childC;
    }
    static class Form {
        @NotNull(groups=A.class) String a;
        @NotNull(groups=B.class) String b;
        @NotNull(groups=D.class) String d;
        @NotNull(groups={Plain.class, Default.class}) String plain;
        @Valid Child child = new Child();
        public void check(@NotNull(groups=A.class) String a,
                          @NotNull(groups=B.class) String b,
                          @NotNull(groups=C.class) String c,
                          @NotNull(groups=D.class) String d,
                          @NotNull String plain) { throw new AssertionError(); }
        @NotNull(groups=B.class)
        public Object result() { throw new AssertionError(); }
    }
    static void show(Set<? extends ConstraintViolation<?>> violations) {
        List<String> paths = new ArrayList<>();
        for (var violation : violations) paths.add(violation.getPropertyPath().toString());
        Collections.sort(paths);
        System.out.println(paths);
    }
    public static void main(String[] args) throws Exception {
        try (var factory = Validation.buildDefaultValidatorFactory()) {
            var validator = factory.getValidator();
            var form = new Form();
            Class<?>[] mixed = {Second.class, Default.class, First.class, Plain.class, First.class};
            var original = mixed.clone();
            show(validator.validate(form, mixed));
            show(validator.validate(form, First.class, Second.class));
            show(validator.validate(form, Plain.class, Nested.class));
            show(validator.validate(form, First.class, First.class));
            show(validator.validateProperty(form, "a", mixed));
            show(validator.validateValue(Form.class, "b", null, mixed));
            form.a = "ok";
            show(validator.validate(form, mixed));
            form.child.childC = "ok";
            show(validator.validate(form, mixed));
            var exec = validator.forExecutables();
            var method = Form.class.getMethod("check", String.class, String.class,
                    String.class, String.class, String.class);
            show(exec.validateParameters(form, method, new Object[5], mixed));
            show(exec.validateParameters(form, method, new Object[]{"ok",null,"ok",null,null}, mixed));
            show(exec.validateReturnValue(form, Form.class.getMethod("result"), null, mixed));
            System.out.println(Arrays.equals(original, mixed));
            try { validator.validate(form, Plain.class, Cycle.class); }
            catch (GroupDefinitionException expected) { System.out.println("cycle"); }
        }
    }
}
