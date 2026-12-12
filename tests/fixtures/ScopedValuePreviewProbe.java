public class ScopedValuePreviewProbe {
    public static void main(String[] args) throws Exception {
        ScopedValue<String> key = ScopedValue.newInstance();
        ScopedValue.runWhere(key, "run", () -> System.out.println(key.get()));
        System.out.println(ScopedValue.getWhere(key, "get", key::get));
        System.out.println(ScopedValue.callWhere(key, "call", key::get));
        System.out.println(ScopedValue.where(key, "carrier").get(key::get));
        System.out.println(key.isBound());
    }
}
