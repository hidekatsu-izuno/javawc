import java.lang.constant.Constable;
import java.lang.constant.ConstantDesc;
import java.lang.invoke.MethodHandles;

public class ConstantValuesProbe {
    public static void main(String[] args) throws Exception {
        var lookup = MethodHandles.lookup();
        for (Constable value : new Constable[] {Integer.valueOf(1000), Long.valueOf(Long.MIN_VALUE),
                Float.valueOf(-0.0f), Double.valueOf(Double.NaN), new String("text")}) {
            ConstantDesc symbol = value.describeConstable().orElseThrow();
            System.out.println(value.getClass().getName() + "/" + (symbol == value)
                    + "/" + (symbol.resolveConstantDesc(lookup) == value));
        }
        Integer i = 54321;
        Long l = 123456789012345L;
        Float f = Float.intBitsToFloat(0x7fc00011);
        Double d = Double.longBitsToDouble(0x7ff8000000000001L);
        System.out.println(i.describeConstable().get().resolveConstantDesc(null) == i);
        System.out.println(l.describeConstable().get().resolveConstantDesc(null) == l);
        System.out.println(Float.floatToRawIntBits(f.describeConstable().get().resolveConstantDesc(null)));
        System.out.println(Double.doubleToRawLongBits(d.describeConstable().get().resolveConstantDesc(null)));
    }
}
