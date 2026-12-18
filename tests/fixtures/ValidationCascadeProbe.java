import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.groups.ConvertGroup;
import jakarta.validation.groups.Default;
import java.util.*;

public class ValidationCascadeProbe {
    interface Extra {}
    @GroupSequence({Default.class, Extra.class})
    interface Ordered {}
    @GroupSequence({Ordered.class})
    interface Nested {}
    @GroupSequence({Cycle.class})
    interface Cycle {}
    static class Root {
        @Valid Branch left;
        Branch branch;
        @Valid public Branch getRight() { return branch; }
        @Valid Root self;
    }
    static class Converted {
        @Valid @ConvertGroup(to=Extra.class) @ConvertGroup(from=Extra.class, to=Default.class)
        Leaf switched;
        @Valid Leaf original;
    }
    static class Branch {
        @Valid Leaf leaf;
        @Valid Root back;
    }
    static class Leaf {
        @NotBlank String name = " ";
        @NotNull(groups=Extra.class) String code;
        @Valid Branch parent;
    }
    static void check(Validator validator, Root root, Class<?>... groups) {
        List<String> paths = new ArrayList<>();
        for (ConstraintViolation<Root> v : validator.validate(root, groups)) {
            if (v.getRootBean() != root || v.getRootBeanClass() != Root.class ||
                    v.getLeafBean() != root.left.leaf) throw new AssertionError("owners");
            List<String> names = new ArrayList<>();
            for (Path.Node n : v.getPropertyPath()) {
                if (n.getKind() != ElementKind.PROPERTY || n.isInIterable())
                    throw new AssertionError("node");
                names.add(n.getName());
            }
            String path = String.join(".", names);
            if (!path.equals(v.getPropertyPath().toString())) throw new AssertionError("path");
            paths.add(path);
        }
        Collections.sort(paths);
        System.out.println(paths);
    }
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator v = factory.getValidator();
            Root root = new Root();
            root.self = root;
            root.left = root.branch = new Branch();
            root.left.leaf = new Leaf();
            root.left.back = root;
            root.left.leaf.parent = root.left;
            check(v, root);
            check(v, root, Extra.class);
            check(v, root, Ordered.class);
            check(v, root, Nested.class);
            // Keep the single-property checks independent of cycle handling.
            root.self = null;
            root.left.back = null;
            root.left.leaf.parent = null;
            System.out.println(v.validateProperty(root, "left").size());
            System.out.println(v.validateValue(Root.class, "left", root.left).size());
            Converted converted = new Converted();
            converted.switched = converted.original = root.left.leaf;
            for (Class<?>[] groups : new Class<?>[][]{{}, {Default.class}, {Extra.class}, {Default.class, Extra.class}}) {
                List<String> paths = new ArrayList<>();
                for (ConstraintViolation<Converted> violation : v.validate(converted, groups))
                    paths.add(violation.getPropertyPath().toString());
                Collections.sort(paths);
                System.out.println(paths);
            }
            root.branch = null;
            check(v, root);
            root.left.leaf.name = "ok";
            check(v, root);
            check(v, root, Nested.class);
            root.left.leaf.code = "set";
            check(v, root, Ordered.class);
            try { v.validate(root, Cycle.class); }
            catch (GroupDefinitionException e) { System.out.println("cycle"); }
            try { v.validate(root, Root.class); }
            catch (ValidationException e) { System.out.println("class"); }
        }
    }
}
