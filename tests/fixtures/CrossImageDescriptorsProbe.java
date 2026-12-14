import java.lang.constant.ConstantDescs;
import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.TypeDescriptor;
import java.lang.management.ManagementFactory;

public class CrossImageDescriptorsProbe {
    static MethodTypeDesc hiddenType;
    static MethodType initializedType;

    public static void main(String[] args) throws Exception {
        var compiler = ManagementFactory.getCompilationMXBean();
        var lookup = MethodHandles.lookup();
        try (var bytes = CrossImageDescriptorsProbe.class.getResourceAsStream("/hidden.bin")) {
            lookup.defineHiddenClass(bytes.readAllBytes(), true);
        }
        long before = compiler.getTotalCompilationTime();
        System.out.println(hiddenType.returnType() == ConstantDescs.CD_String);
        System.out.println(hiddenType.parameterType(0) == ConstantDescs.CD_int);
        MethodType fromDescriptor = (MethodType) hiddenType.resolveConstantDesc(lookup);
        System.out.println(fromDescriptor == MethodType.methodType(String.class, int.class));
        System.out.println(initializedType == fromDescriptor);
        TypeDescriptor.OfMethod<?, ?> erased = hiddenType;
        System.out.println(erased.returnType().descriptorString());
        System.out.println(initializedType.returnType() == String.class);
        System.out.println(initializedType.parameterType(0) == int.class);
        if (args.length != 0) {
            long elapsed = compiler.getTotalCompilationTime() - before;
            if (elapsed != 0) throw new AssertionError("extra compilation: " + elapsed + " ms");
        }
    }
}

final class DescriptorInitializer {
    static {
        CrossImageDescriptorsProbe.hiddenType = MethodTypeDesc.of(ConstantDescs.CD_String, ConstantDescs.CD_int);
        CrossImageDescriptorsProbe.initializedType = MethodType.methodType(String.class, int.class);
    }
}
