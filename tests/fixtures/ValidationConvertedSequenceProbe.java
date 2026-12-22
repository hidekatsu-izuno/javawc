import jakarta.validation.*;
import jakarta.validation.constraints.NotNull;
import jakarta.validation.groups.*;
import java.util.*;

public class ValidationConvertedSequenceProbe {
    interface First {}
    interface Last {}
    interface Other {}
    @GroupSequence({First.class, Last.class}) interface Ordered {}
    @GroupSequence({Ordered.class}) interface Nested {}
    static class Leaf {
        @NotNull(groups=First.class) String first;
        @NotNull(groups=Last.class) String last;
        @NotNull(groups=Other.class) String other;
    }
    static class Parent {
        @NotNull String missing;
        @Valid @ConvertGroup(to=Nested.class) Leaf single = new Leaf();
        List<@Valid @ConvertGroup(to=Ordered.class) Leaf> rows = List.of(new Leaf(), new Leaf());
        public void write(@Valid @ConvertGroup(to=Ordered.class) Leaf value) {
            throw new AssertionError();
        }
        @Valid @ConvertGroup(to=Nested.class)
        public Leaf read() { throw new AssertionError(); }
    }
    static void show(Parent root, Set<? extends ConstraintViolation<?>> failures) {
        List<String> paths = new ArrayList<>();
        for (var failure : failures) {
            if (failure.getRootBean() != root || failure.getRootBeanClass() != Parent.class)
                throw new AssertionError("root");
            if (failure.getLeafBean() != root && !(failure.getLeafBean() instanceof Leaf))
                throw new AssertionError("leaf");
            paths.add(failure.getPropertyPath().toString());
        }
        Collections.sort(paths);
        System.out.println(paths);
    }
    public static void main(String[] args) throws Exception {
        try (var factory = Validation.buildDefaultValidatorFactory()) {
            var validator = factory.getValidator();
            Parent root = new Parent();
            root.rows.get(1).first = "ok";
            show(root, validator.validate(root));
            root.single.first = "ok";
            show(root, validator.validate(root, Default.class));
            show(root, validator.validate(root, Other.class, Default.class));
            var exec = validator.forExecutables();
            var write = Parent.class.getMethod("write", Leaf.class);
            var read = Parent.class.getMethod("read");
            show(root, exec.validateParameters(root, write, new Object[]{root.single}));
            show(root, exec.validateReturnValue(root, read, root.single));
            root.single.last = "ok";
            show(root, validator.validate(root));
            show(root, exec.validateReturnValue(root, read, root.single));
        }
    }
}
