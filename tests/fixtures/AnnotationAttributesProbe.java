import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public class AnnotationAttributesProbe {
    static ClassModel parse(String name) throws Exception {
        byte[] bytes = AnnotationAttributesProbe.class.getResourceAsStream(name).readAllBytes();
        return ClassFile.of().parse(bytes);
    }

    static void raw(AttributedElement element) {
        for (var a : element.attributes()) {
            if (a instanceof UnknownAttribute unknown) {
                var value = unknown.contents();
                if (value.length != 0) value[0]++;
                System.out.println(unknown.attributeName().stringValue() + Arrays.toString(unknown.contents()));
            }
            if (a instanceof SourceDebugExtensionAttribute debug) {
                var data = debug.contents();
                var unbound = SourceDebugExtensionAttribute.of(data);
                data[1]++;
                System.out.println(Arrays.toString(debug.contents()));
                System.out.println(Arrays.toString(unbound.contents()));
                if (unbound.contents() != data) throw new AssertionError();
            }
            if (a instanceof CodeAttribute code) raw(code);
        }
    }

    public static void main(String[] args) throws Exception {
        var model = parse("annotated.bin");
        var first = model.findAttribute(Attributes.runtimeVisibleAnnotations()).orElseThrow().annotations().get(0);
        var second = model.findAttribute(Attributes.runtimeInvisibleAnnotations()).orElseThrow().annotations().get(0);
        var array = new Annotation[] {first, second};
        var visible = RuntimeVisibleAnnotationsAttribute.of(array);
        var hidden = RuntimeInvisibleAnnotationsAttribute.of(array);
        array[0] = second;
        if (RuntimeVisibleAnnotationsAttribute.of(visible.annotations()).annotations().get(0) != first
                || RuntimeInvisibleAnnotationsAttribute.of(hidden.annotations()).annotations().get(0) != first)
            throw new AssertionError();
        var inner = new ArrayList<>(visible.annotations());
        var outer = new ArrayList<List<Annotation>>();
        outer.add(inner);
        outer.add(List.of());
        var vp = RuntimeVisibleParameterAnnotationsAttribute.of(outer);
        var hp = RuntimeInvisibleParameterAnnotationsAttribute.of(outer);
        inner.clear();
        outer.clear();
        for (var params : List.of(vp.parameterAnnotations(), hp.parameterAnnotations())) {
            System.out.println(params.size() + " " + params.get(0).size() + " " + params.get(1).size());
            if (params.get(0).get(1) != second) throw new AssertionError();
            try {
                params.get(0).add(first);
                throw new AssertionError();
            } catch (UnsupportedOperationException expected) {
                System.out.println("immutable");
            }
        }
        for (var method : parse("defaults.bin").methods()) {
            var v = method.findAttribute(Attributes.annotationDefault()).orElseThrow().defaultValue();
            if (AnnotationDefaultAttribute.of(v).defaultValue() != v) throw new AssertionError();
            System.out.println(v.tag());
        }
        var raw = parse("raw.bin");
        raw(raw);
        raw(raw.fields().get(0));
        raw(raw.methods().get(0));
    }
}
