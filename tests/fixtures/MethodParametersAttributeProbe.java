import java.lang.classfile.Attributes;
import java.lang.classfile.ClassFile;
import java.lang.classfile.MethodModel;
import java.lang.classfile.attribute.MethodParameterInfo;
import java.lang.classfile.attribute.MethodParametersAttribute;
import java.lang.reflect.AccessFlag;
import java.util.ArrayList;
import java.util.Optional;

public class MethodParametersAttributeProbe {
    static void target(final long 数, String label, double... values) {}

    static void show(MethodParametersAttribute attr) {
        System.out.println(attr.attributeName().stringValue() + " " + attr.parameters().size());
        for (MethodParameterInfo parameter : attr.parameters()) {
            System.out.println((parameter.name().isPresent() ? parameter.name().get().stringValue() : "-")
                    + " " + parameter.flagsMask() + " " + parameter.flags().size()
                    + " " + parameter.has(AccessFlag.FINAL) + " " + parameter.has(AccessFlag.MANDATED)
                    + " " + parameter.has(AccessFlag.MODULE));
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = MethodParametersAttributeProbe.class
                .getResourceAsStream("MethodParametersAttributeProbe.class").readAllBytes();
        for (MethodModel method : ClassFile.of().parse(bytes).methods()) {
            var attr = method.findAttribute(Attributes.methodParameters());
            System.out.println(method.methodName().stringValue() + " " + attr.isPresent());
            if (attr.isPresent()) show(attr.get());
        }

        var first = MethodParameterInfo.of(Optional.of("x"), AccessFlag.FINAL, AccessFlag.SYNTHETIC);
        var second = MethodParameterInfo.ofParameter(Optional.empty(), 0x8000);
        var third = MethodParameterInfo.of(first.name(), 0);
        var array = new MethodParameterInfo[]{first, second, third};
        var made = MethodParametersAttribute.of(array);
        array[0] = second;
        show(made);
        var copy = new ArrayList<>(made.parameters());
        var fromList = MethodParametersAttribute.of(copy);
        copy.clear();
        show(fromList);
        show(MethodParametersAttribute.of());
        try {
            made.parameters().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        try {
            MethodParameterInfo.of(Optional.empty(), AccessFlag.MODULE);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid flag");
        }
        var invalid = MethodParameterInfo.ofParameter(Optional.of("bad"), 17);
        System.out.println(invalid.has(AccessFlag.FINAL));
        try {
            invalid.flags();
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid mask");
        }
    }
}
