import java.lang.constant.*;
import static java.lang.constant.ConstantDescs.*;

public class DynamicFactoryProbe {
    public static void main(String[] args) {
        DynamicConstantDesc<?> empty = DynamicConstantDesc.of(BSM_NULL_CONSTANT);
        System.out.println(empty.constantName() + "/" + empty.constantType().displayName());
        System.out.println(empty.equals(DynamicConstantDesc.of(BSM_NULL_CONSTANT, new ConstantDesc[0])));
        ConstantDesc[] values = { "before" };
        DynamicConstantDesc<?> named = DynamicConstantDesc.ofNamed(BSM_EXPLICIT_CAST, "item", CD_String, values);
        values[0] = "after";
        System.out.println(named.constantName() + "/" + named.bootstrapArgs()[0]);
        System.out.println(named.bootstrapMethod() == BSM_EXPLICIT_CAST);
        System.out.println(DynamicConstantDesc.ofCanonical(BSM_NULL_CONSTANT, "_", CD_Object, new ConstantDesc[0]) == NULL);
        System.out.println(DynamicConstantDesc.ofCanonical(BSM_PRIMITIVE_CLASS, "I", CD_Class, new ConstantDesc[0]).equals(CD_int));
        DirectMethodHandleDesc copy = MethodHandleDesc.ofMethod(
                BSM_NULL_CONSTANT.kind(), BSM_NULL_CONSTANT.owner(),
                BSM_NULL_CONSTANT.methodName(), BSM_NULL_CONSTANT.invocationType());
        System.out.println(DynamicConstantDesc.ofCanonical(copy, "_", CD_Object, new ConstantDesc[0]) == NULL);
        ConstantDesc fallback = DynamicConstantDesc.ofCanonical(
                BSM_PRIMITIVE_CLASS, "unknown", CD_Class, new ConstantDesc[0]);
        System.out.println(fallback.equals(DynamicConstantDesc.ofNamed(BSM_PRIMITIVE_CLASS, "unknown", CD_Class)));
        try { DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "invalid.name", CD_Object); }
        catch (IllegalArgumentException expected) { System.out.println("invalid"); }
    }
}
