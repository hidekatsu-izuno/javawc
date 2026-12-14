import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodType;
import java.lang.invoke.TypeDescriptor;
import java.lang.invoke.TypeDescriptor.OfField;
import java.lang.invoke.TypeDescriptor.OfMethod;

public class TypeDescriptorProbe {
    static void show(TypeDescriptor value) {
        System.out.println(value.descriptorString());
    }

    static <F extends OfField<F>, M extends OfMethod<F, M>>
    void check(M method, F field, F[] arguments) {
        System.out.println(field.isPrimitive() && !field.isArray());
        F array = field.arrayType();
        System.out.println(array.isArray() && array.componentType().equals(field));
        System.out.println(field.componentType() == null);
        show(array);
        show(method);
        show(method.returnType());
        System.out.println(method.parameterCount());
        show(method.parameterType(0));
        show(method.parameterArray()[0]);
        show(method.parameterList().get(0));
        show(method.changeReturnType(field));
        show(method.changeParameterType(0, field));
        show(method.insertParameterTypes(1, arguments));
        show(method.dropParameterTypes(0, 1));
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    static void reject(OfMethod method, OfField wrong) {
        try {
            method.changeReturnType(wrong);
            throw new AssertionError();
        } catch (ClassCastException expected) {
            System.out.println("field cast");
        }
        try {
            method.insertParameterTypes(0, new OfField[0]);
            throw new AssertionError();
        } catch (ClassCastException expected) {
            System.out.println("array cast");
        }
    }

    public static void main(String[] args) {
        MethodType real = MethodType.methodType(String.class, int.class);
        MethodTypeDesc symbol = MethodTypeDesc.ofDescriptor("(I)Ljava/lang/String;");
        ClassDesc wide = ClassDesc.ofDescriptor("J");
        check(real, long.class, new Class<?>[] {long.class, byte.class});
        check(symbol, wide, new ClassDesc[] {wide, ClassDesc.ofDescriptor("B")});
        reject(real, wide);
        reject(symbol, long.class);
    }
}
