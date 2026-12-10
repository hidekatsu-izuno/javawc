public final class ClassSignerOverrideProbe extends ClassLoader {
    static final class Sample {}
    public static void main(String[] args) {
        ClassSignerOverrideProbe loader = new ClassSignerOverrideProbe();
        Class<?> type = Sample.class;
        String[] signers = new String[] { "first", "second" };
        loader.setSigners(type, signers);
        Object[] first = type.getSigners();
        System.out.println("array=" + first.getClass().getName()
                + ":" + (first == signers) + ":" + (first == type.getSigners()));
        first[0] = "changed-copy";
        signers[1] = "changed-source";
        Object[] second = type.getSigners();
        System.out.println("changes=" + second[0] + ":" + second[1]);
        System.out.println("domain=" + (type.getProtectionDomain().getCodeSource().getCertificates() == null));
        loader.setSigners(type, null);
        System.out.println("cleared=" + (type.getSigners() == null));
        loader.setSigners(Sample[].class, signers);
        loader.setSigners(int.class, signers);
        System.out.println("types=" + (Sample[].class.getSigners() == null)
                + ":" + (int.class.getSigners() == null));
        loader.setSigners(String.class, signers);
        System.out.println("bootstrap=" + String.class.getSigners()[0]);
        loader.setSigners(String.class, null);
        try { loader.setSigners(null, signers); }
        catch (NullPointerException error) { System.out.println("null=" + error.getClass().getName()); }
    }
}
