import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.util.Arrays;

public class EditDescriptorsProbe {
    static void check(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
    }

    public static void main(String[] args) {
        ClassDesc outer = ClassDesc.of("missing.pkg", "Outer");
        ClassDesc nested = outer.nested("Inner", "More", "Leaf");
        System.out.println(nested.descriptorString());
        System.out.println(outer.nested("Inner").displayName());
        System.out.println(ClassDesc.of("", "Top").descriptorString());
        ClassDesc i = int.class.describeConstable().get(), v = void.class.describeConstable().get();
        ClassDesc[] parameters = {i, nested.arrayType(), outer};
        MethodTypeDesc type = MethodTypeDesc.of(v, parameters);
        parameters[1] = i;
        System.out.println(type.descriptorString());
        System.out.println(type.changeReturnType(nested).changeParameterType(0, outer).descriptorString());
        System.out.println(type.dropParameterTypes(1, 3).descriptorString());
        System.out.println(type.insertParameterTypes(0, nested, i).insertParameterTypes(5, outer).descriptorString());
        System.out.println(MethodTypeDesc.of(i).descriptorString());
        System.out.println(type.equals(MethodTypeDesc.ofDescriptor(type.descriptorString())));
        check(() -> i.nested("Bad"));
        check(() -> outer.arrayType().nested("Bad", "Inner"));
        check(() -> outer.nested(""));
        check(() -> outer.nested("Good", "Bad.Name"));
        check(() -> outer.nested("Good", (String[])null));
        check(() -> ClassDesc.of("a..b", "C"));
        check(() -> ClassDesc.of("a", "B.C"));
        check(() -> ClassDesc.of("a", ""));
        check(() -> type.dropParameterTypes(3, 3));
        check(() -> type.dropParameterTypes(0, 0));
        check(() -> type.dropParameterTypes(2, 1));
        check(() -> type.dropParameterTypes(-1, 2));
        check(() -> type.dropParameterTypes(0, 4));
        check(() -> type.changeParameterType(-1, i));
        check(() -> type.changeParameterType(0, v));
        check(() -> type.insertParameterTypes(4, i));
        check(() -> type.insertParameterTypes(-1, i));
        check(() -> type.insertParameterTypes(1, v));
        check(() -> type.insertParameterTypes(1, (ClassDesc[])null));
        check(() -> type.changeReturnType(null));
        check(() -> MethodTypeDesc.of(i, (ClassDesc)null));
        check(() -> MethodTypeDesc.of(i, v));
        ClassDesc[] many = new ClassDesc[256];
        Arrays.fill(many, i);
        check(() -> MethodTypeDesc.of(v, many));
    }
}
