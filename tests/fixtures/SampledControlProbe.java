import javax.sound.sampled.*;

public class SampledControlProbe {
    private static class Level extends FloatControl {
        Level(float initial) {
            super(Type.MASTER_GAIN, -10, 6, 0.5f, -1, initial, "dB", null, "zero", "max");
        }
    }

    public static void main(String[] args) {
        BooleanControl mute = new BooleanControl(BooleanControl.Type.MUTE, true, "on", "off") {};
        System.out.println(mute);
        mute.setValue(false);
        System.out.println(mute);

        Level level = new Level(-2);
        System.out.println(level + "/" + level.getMinLabel() + "/" + level.getMidLabel());
        level.shift(-2, 5, 0);
        System.out.println(level.getValue());
        try { new Level(7); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("initial"); }
        try { level.shift(-11, 2, 0); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("from"); }
        try { level.shift(2, 7, 0); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("to"); }
        System.out.println(level);

        EnumControl effect = new EnumControl(EnumControl.Type.REVERB,
                new Object[]{"room", "hall"}, "room") {};
        System.out.println(effect);
        effect.getValues()[1] = "other";
        effect.setValue(new String("hall"));
        System.out.println(effect.getValues()[1] + "/" + effect.getValue());
        try { effect.setValue("other"); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("enum"); }

        CompoundControl.Type group = new CompoundControl.Type("Group") {};
        CompoundControl controls = new CompoundControl(group, new Control[]{mute, level, effect}) {};
        controls.getMemberControls()[0] = null;
        System.out.println(controls.getMemberControls()[0].getType());
    }
}
