import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.lang.constant.ClassDesc;
import java.util.ArrayList;
import java.util.List;

public class AnnotationFactoryProbe {
    enum Test { ONE }
    static void show(Annotation a) {
        System.out.println(a.classSymbol().descriptorString() + " " + a.elements().size());
        for (var e : a.elements()) {
            System.out.println(e.name().stringValue());
            show(e.value());
        }
    }

    static void show(AnnotationValue value) {
        System.out.println((char)value.tag());
        if (value instanceof AnnotationValue.OfConstant c) {
            System.out.println(c.resolvedValue());
            System.out.println(c.constant().constantValue());
        } else if (value instanceof AnnotationValue.OfArray a) {
            System.out.println(a.values().size());
            for (var child : a.values()) show(child);
        } else if (value instanceof AnnotationValue.OfAnnotation a) {
            show(a.annotation());
        } else if (value instanceof AnnotationValue.OfClass c) {
            System.out.println(c.classSymbol().descriptorString());
        } else if (value instanceof AnnotationValue.OfEnum e) {
            System.out.println(e.classSymbol().descriptorString() + " " + e.constantName().stringValue());
        } else throw new AssertionError();
    }

    public static void main(String[] args) {
        var pool = ConstantPoolBuilder.of();
        var utf = pool.utf8Entry("Lp/Marker;");
        var desc = ClassDesc.of("p.Marker");
        var name = pool.utf8Entry("name");
        var constant = pool.intEntry(65535);
        var narrow = AnnotationValue.ofByte(constant);
        if (narrow.constant() != constant || narrow.byteValue() != -1) throw new AssertionError();
        var element = AnnotationElement.of(name, narrow);
        if (element.name() != name || element.value() != narrow) throw new AssertionError();
        var nested = Annotation.of(utf, element);
        if (nested.className() != utf) throw new AssertionError();
        AnnotationElement[] elements = {
            AnnotationElement.ofBoolean("z", true), AnnotationElement.ofByte("b", (byte)-128),
            AnnotationElement.ofShort("s", (short)-300), AnnotationElement.ofInt("i", 12345),
            AnnotationElement.ofChar("c", '漢'), AnnotationElement.ofLong("l", -4000000000L),
            AnnotationElement.ofDouble("d", 1.25), AnnotationElement.ofFloat("f", 3.5f),
            AnnotationElement.ofString("str", "文字"), AnnotationElement.ofClass("cl", desc),
            AnnotationElement.ofAnnotation("nested", nested),
            AnnotationElement.ofArray("values", AnnotationValue.ofShort(constant),
                    AnnotationValue.ofBoolean(constant), AnnotationValue.ofEnum(utf, name)),
            AnnotationElement.of("empty", AnnotationValue.ofArray(List.of()))
        };
        var a = Annotation.of(desc, elements);
        elements[0] = element;
        var copy = Annotation.of(utf, a.elements());
        var mutable = new ArrayList<>(copy.elements());
        var last = Annotation.of(desc, mutable);
        mutable.clear();
        show(last);
        show(AnnotationValue.of(new Object[] {
            new boolean[] {false,true}, new char[] {'A'}, new byte[] {-12}, new short[] {-345},
            new int[] {100000}, new long[] {-9999999999L}, new double[] {-1.5}, new float[] {2.5f},
            new String[] {"text"}, Test.ONE, desc
        }));
        try {
            AnnotationValue.of(new Object());
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid");
        }
        try {
            AnnotationValue.of(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
