import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.valueextraction.*;
import java.util.*;

public class ValidationExtractorProbe {
    static class Box<T> {
        final T item;
        final int mode;
        Box(T item, int mode) { this.item = item; this.mode = mode; }
    }
    interface Contract extends ValueExtractor<Box<@ExtractedValue ?>> {}
    public static abstract class Base implements Contract {}
    public static class BoxReader extends Base {
        public void extractValues(Box<?> box, ValueReceiver receiver) {
            switch (box.mode) {
                case 0: receiver.value(null, box.item); break;
                case 1: receiver.value("content", box.item); break;
                case 2: receiver.iterableValue("item", box.item); break;
                case 3: receiver.indexedValue("slot", 7, box.item); break;
                case 4: receiver.keyedValue("entry", "key", box.item); break;
                case 5:
                    receiver.indexedValue("slot", 0, box.item);
                    receiver.indexedValue("slot", 1, box.item);
                    break;
                case 7:
                    Inner bean = (Inner) box.item;
                    receiver.indexedValue("slot", 2, bean);
                    bean.name = "updated";
                    receiver.indexedValue("slot", 3, bean);
                    break;
                case 6: throw new IllegalStateException("broken");
            }
        }
    }
    static class Inner { @NotNull String name; }
    Box<@NotBlank String> text;
    Box<@Valid Inner> child;
    Box<List<@NotNull String>> nested;
    Box<Box<@NotNull String>> twice;
    @Valid Box<Inner> legacy;
    List<Box<@NotNull String>> list;
    static void show(Validator validator, ValidationExtractorProbe probe) {
        List<String> results = new ArrayList<>();
        for (var violation : validator.validate(probe)) {
            String row = violation.getPropertyPath()+" "+violation.getInvalidValue();
            for (Path.Node node : violation.getPropertyPath()) {
                row += " "+node.getKind()+"/"+node.getName()+"/"+node.isInIterable()+"/"+node.getIndex()+"/"+node.getKey();
                if (node.getKind() == ElementKind.CONTAINER_ELEMENT) {
                    var element = node.as(Path.ContainerElementNode.class);
                    row += "/"+element.getContainerClass().getSimpleName()+"/"+element.getTypeArgumentIndex();
                }
            }
            results.add(row);
        }
        Collections.sort(results);
        for (String row : results) System.out.println(row);
    }
    public Box<@NotNull String> echo(Box<@NotBlank String> box) { throw new AssertionError(); }
    public static void main(String[] args) throws Exception {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator v = factory.getValidator();
            ValidationExtractorProbe p = new ValidationExtractorProbe();
            for (int mode = 0; mode < 6; mode++) {
                p.text = new Box<>(" ", mode);
                p.child = new Box<>(new Inner(), mode);
                show(v, p);
            }
            p.text = null;
            p.child = new Box<>(new Inner(), 7);
            show(v, p);
            p.child = null;
            var method = ValidationExtractorProbe.class.getMethod("echo", Box.class);
            var exec = v.forExecutables();
            for (var error : exec.validateParameters(p, method, new Object[]{new Box<>("", 3)}))
                System.out.println(error.getPropertyPath());
            for (var error : exec.validateReturnValue(p, method, new Box<>(null, 4)))
                System.out.println(error.getPropertyPath());
            p.list = List.of(new Box<>(null, 3));
            p.nested = new Box<>(Arrays.asList("ok", null), 4);
            show(v, p);
            p.nested = new Box<>(Arrays.asList("ok", null), 0);
            p.list = null;
            p.twice = new Box<>(new Box<>(null, 3), 0);
            p.legacy = new Box<>(new Inner(), 3);
            show(v, p);
            p.text = new Box<>("bad", 6);
            try { v.validateProperty(p, "text"); }
            catch (ValidationException e) { System.out.println(e.getClass()+" "+e.getCause().getClass()); }
        }
    }
}
