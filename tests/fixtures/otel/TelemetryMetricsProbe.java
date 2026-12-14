import io.opentelemetry.api.*;
import io.opentelemetry.api.metrics.*;
import java.util.Arrays;

public final class TelemetryMetricsProbe {
    private static int calls;
    public static void main(String[] args) {
        Meter direct = OpenTelemetry.noop().getMeter("direct");
        System.out.println(GlobalOpenTelemetry.isSet());
        MeterProvider provider = GlobalOpenTelemetry.getMeterProvider();
        System.out.println(GlobalOpenTelemetry.isSet());
        Meter meter = GlobalOpenTelemetry.meterBuilder("service")
            .setInstrumentationVersion("1.0").setSchemaUrl("https://example.org/").build();
        System.out.println(direct == provider.get("another"));
        System.out.println(GlobalOpenTelemetry.getMeter("service") == meter);
        System.out.println(MeterProvider.noop().get("test") == direct);
        LongCounter count = meter.counterBuilder("count").setDescription("events").setUnit("1").build();
        DoubleCounter sum = meter.counterBuilder("amount").ofDoubles().setUnit("m").build();
        LongUpDownCounter current = meter.upDownCounterBuilder("current").build();
        DoubleUpDownCounter balance = meter.upDownCounterBuilder("balance").ofDoubles().build();
        DoubleGauge gauge = meter.gaugeBuilder("rate").build();
        LongGauge total = meter.gaugeBuilder("total").ofLongs().build();
        DoubleHistogram duration = meter.histogramBuilder("duration")
            .setExplicitBucketBoundariesAdvice(Arrays.asList(0.1, 0.5)).build();
        LongHistogram size = meter.histogramBuilder("size").ofLongs()
            .setExplicitBucketBoundariesAdvice(Arrays.asList(10L, 100L)).build();
        count.add(1);
        sum.add(0.5);
        current.add(-1);
        balance.add(-2.5);
        gauge.set(2.0);
        total.set(12L);
        duration.record(0.125);
        size.record(42L);
        System.out.println(count.isEnabled() + "/" + sum.isEnabled() + "/" + current.isEnabled()
            + "/" + balance.isEnabled() + "/" + gauge.isEnabled() + "/" + total.isEnabled()
            + "/" + duration.isEnabled() + "/" + size.isEnabled());
        System.out.println(count == meter.counterBuilder("another").build());

        ObservableLongMeasurement c = meter.counterBuilder("requests").buildObserver();
        ObservableDoubleMeasurement g = meter.gaugeBuilder("load").buildObserver();
        c.record(3);
        g.record(1.5);
        BatchCallback batch = meter.batchCallback(() -> { calls++; c.record(4); g.record(1.2); }, c, g);
        ObservableLongCounter callback = meter.counterBuilder("counter").buildWithCallback(m -> {
            calls++;
            m.record(1);
        });
        meter.gaugeBuilder("gauge").buildWithCallback(m -> calls++).close();
        meter.upDownCounterBuilder("updown").ofDoubles().buildWithCallback(m -> calls++).close();
        callback.close();
        callback.close();
        batch.close();
        batch.close();
        System.out.println("callbacks=" + calls);
    }
}
