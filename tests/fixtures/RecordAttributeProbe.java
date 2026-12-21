import java.lang.annotation.*;
import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.constant.ClassDesc;
import java.util.ArrayList;
import java.util.List;

public class RecordAttributeProbe {
    @Target(ElementType.RECORD_COMPONENT)
    @Retention(RetentionPolicy.RUNTIME)
    @interface Marker { String value(); }
    @Target(ElementType.RECORD_COMPONENT)
    @interface Hidden {}
    @Target(ElementType.FIELD)
    @Retention(RetentionPolicy.RUNTIME)
    @interface FieldOnly {}

    record Sample<T>(@Marker("one") @Hidden @FieldOnly List<T> items,
                     @Marker("two") int[] numbers, long id, T value) {}

    static void show(RecordAttribute record) {
        System.out.println(record.attributeName().stringValue() + " " + record.components().size());
        for (var part : record.components()) {
            System.out.println(part.name().stringValue() + " " + part.descriptor().stringValue()
                    + " " + part.descriptorSymbol().displayName() + " " + part.attributes().size());
            for (var attr : part.attributes()) {
                System.out.println(attr.attributeName().stringValue());
                if (attr instanceof RuntimeVisibleAnnotationsAttribute visible) {
                    for (var a : visible.annotations()) {
                        System.out.println(a.className().stringValue());
                        for (var pair : a.elements()) {
                            System.out.println(pair.name().stringValue() + " "
                                    + ((AnnotationValue.OfString) pair.value()).stringValue());
                        }
                    }
                }
                if (attr instanceof RuntimeInvisibleAnnotationsAttribute hidden)
                    for (var a : hidden.annotations()) System.out.println(a.className().stringValue());
            }
            var signature = part.findAttribute(Attributes.signature());
            if (signature.isPresent()) System.out.println(signature.get().signature().stringValue());
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = RecordAttributeProbe.class.getResourceAsStream("sample.bin").readAllBytes();
        var model = ClassFile.of().parse(bytes);
        var record = model.findAttribute(Attributes.record()).orElseThrow();
        show(record);
        System.out.println(model.fields().get(0).findAttribute(Attributes.runtimeVisibleAnnotations())
                .orElseThrow().annotations().get(0).className().stringValue());
        var first = record.components().get(0);
        var attributes = new ArrayList<>(first.attributes());
        var copied = RecordComponentInfo.of(first.name(), first.descriptor(), attributes);
        var renamed = RecordComponentInfo.of("renamed", first.descriptorSymbol(), attributes);
        attributes.clear();
        var plain = RecordComponentInfo.of("count", ClassDesc.ofDescriptor("I"));
        Attribute<?>[] array = {first.findAttribute(Attributes.signature()).orElseThrow()};
        var typed = RecordComponentInfo.of(first.name(), first.descriptor(), array);
        array[0] = null;
        var parts = new RecordComponentInfo[]{copied, renamed, plain, typed};
        var built = RecordAttribute.of(parts);
        parts[0] = null;
        show(built);
        var list = new ArrayList<>(built.components());
        var snapshot = RecordAttribute.of(list);
        list.clear();
        System.out.println(snapshot.components().size());
        show(RecordAttribute.of());
        try {
            copied.attributes().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
        try {
            RecordAttribute.of(parts);
            throw new AssertionError();
        } catch (NullPointerException expected) { System.out.println("null component"); }
    }
}
