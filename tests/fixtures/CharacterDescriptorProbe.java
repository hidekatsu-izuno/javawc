import java.lang.constant.ConstantDesc;
import java.lang.constant.ConstantDescs;
import java.lang.constant.DynamicConstantDesc;
import java.lang.invoke.MethodHandles;

public class CharacterDescriptorProbe {
    public static void main(String[] args) throws ReflectiveOperationException {
        for (char ch : new char[]{0, 1, 'A', '語', '\ud800', '\uffff'}) {
            DynamicConstantDesc<Character> d = Character.valueOf(ch).describeConstable().get();
            if (!"_".equals(d.constantName()) || d.constantType() != ConstantDescs.CD_char
                    || d.bootstrapMethod() != ConstantDescs.BSM_EXPLICIT_CAST) {
                throw new AssertionError("descriptor");
            }
            ConstantDesc[] arguments = d.bootstrapArgs();
            if (arguments.length != 1 || !Integer.valueOf(ch).equals(arguments[0])) {
                throw new AssertionError("argument");
            }
            arguments[0] = null;
            System.out.println(d.bootstrapArgsList().get(0));
            System.out.println(d.toString());
            System.out.println((int) d.resolveConstantDesc(MethodHandles.lookup()).charValue());
        }
    }
}
