import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;

public class SymbolicDescriptorProbe {
    public static void main(String[] args) {
        ClassDesc missing = ClassDesc.of("unavailable.pkg.Sample$Nested");
        System.out.println(missing.descriptorString());
        System.out.println(missing.packageName() + "/" + missing.displayName());
        System.out.println(missing.componentType() == null);
        System.out.println(missing.isClassOrInterface() + "/" + missing.isPrimitive());
        ClassDesc array = missing.arrayType(2);
        System.out.println(array.isArray() + "/" + array.packageName() + "/" + array.displayName());
        System.out.println(array.componentType().equals(missing.arrayType()));
        MethodTypeDesc method = MethodTypeDesc.ofDescriptor("(Ljava/lang/String;[[IZ)Ljava/util/List;");
        System.out.println(method.descriptorString());
        System.out.println(method.displayDescriptor());
        System.out.println(method.parameterCount());
        System.out.println(method.returnType().packageName());
        for (ClassDesc param : method.parameterList()) {
            System.out.println(param.descriptorString() + "/" + param.displayName() + "/" + param.isPrimitive());
        }
        ClassDesc[] params = method.parameterArray();
        params[0] = missing;
        System.out.println(method.parameterType(0).displayName());
        System.out.println(MethodTypeDesc.ofDescriptor("()V").returnType().displayName());
        try { method.parameterType(-1); }
        catch (ArrayIndexOutOfBoundsException e) { System.out.println("bounds"); }
        try { ClassDesc.ofDescriptor("[V"); }
        catch (IllegalArgumentException e) { System.out.println("void array"); }
        try { MethodTypeDesc.ofDescriptor("(I)VX"); }
        catch (IllegalArgumentException e) { System.out.println("trailing"); }
    }
}
