import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.util.ArrayList;
import java.util.List;

public class DescriptorListProbe {
    public static void main(String[] args) {
        ClassDesc result = void.class.describeConstable().get();
        ClassDesc element = ClassDesc.of("unknown", "Value");
        List<ClassDesc> parameters = new ArrayList<>();
        parameters.add(element);
        parameters.add(element.arrayType(2));
        MethodTypeDesc type = MethodTypeDesc.of(result, parameters);
        parameters.clear();
        System.out.println(type.descriptorString());
        System.out.println(MethodTypeDesc.of(result, parameters).equals(MethodTypeDesc.of(result)));
        try {
            MethodTypeDesc.of(result, List.of(result));
        } catch (IllegalArgumentException e) {
            System.out.println("void");
        }
        try {
            MethodTypeDesc.of(result, (List<ClassDesc>) null);
        } catch (NullPointerException e) {
            System.out.println("null");
        }
    }
}
