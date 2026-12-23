import java.text.ChoiceFormat;

public class ChoiceArraysProbe {
    public static void main(String[] args) {
        System.out.println(new ChoiceFormat(" 0x1.0p-1D #half|1f#one|0x1p1#two").toPattern());
        double[] limits = {0, 1, ChoiceFormat.nextDouble(1)};
        String[] labels = {"zero", "one", "many"};
        ChoiceFormat format = new ChoiceFormat(limits, labels);
        limits[1] = 9;
        labels[1] = "changed";
        System.out.println(format.toPattern());
        System.out.println(format.format(1));
        System.out.println(format.format(2));
        System.out.println(format.getLimits()[1]);
        System.out.println(format.getFormats()[2]);
        format.getFormats()[0] = "changed";
        format.getLimits()[0] = -1;
        ChoiceFormat copy = (ChoiceFormat)format.clone();
        System.out.println(format.equals(copy));
        System.out.println(format.hashCode());
        copy.setChoices(new double[]{0}, new String[]{"none"});
        System.out.println(format.equals(copy));
        System.out.println(copy.format(0));
        System.out.println(format.format(0));
        System.out.println(ChoiceFormat.nextDouble(2, false) == ChoiceFormat.previousDouble(2));
        try { copy.setChoices(new double[]{1}, labels); } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
