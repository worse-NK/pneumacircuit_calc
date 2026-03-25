use std::collections::HashMap;
use std::fs;

use plotters::prelude::*;

use crate::IterationData;

fn write_csv_pressures(iterations: &[IterationData], path: &str) {
    let mut out = String::from("t,P1,P2,P3,P4\n");
    for it in iterations {
        let mut p = [0.0; 4];
        for tank in &it.tanks {
            if (1..=4).contains(&tank.id) {
                p[tank.id - 1] = tank.p;
            }
        }
        out.push_str(&format!(
            "{:.6},{:.6},{:.6},{:.6},{:.6}\n",
            it.t, p[0], p[1], p[2], p[3]
        ));
    }
    fs::write(path, out).expect("Не удалось записать CSV давлений");
}

fn write_csv_temperatures(iterations: &[IterationData], path: &str) {
    let mut out = String::from("t,T1,T2,T3,T4\n");
    for it in iterations {
        let mut t = [0.0; 4];
        for tank in &it.tanks {
            if (1..=4).contains(&tank.id) {
                t[tank.id - 1] = tank.t;
            }
        }
        out.push_str(&format!(
            "{:.6},{:.6},{:.6},{:.6},{:.6}\n",
            it.t, t[0], t[1], t[2], t[3]
        ));
    }
    fs::write(path, out).expect("Не удалось записать CSV температур");
}

fn write_csv_flows(iterations: &[IterationData], path: &str) {
    let mut out = String::from("t,link,from,to,rate,temp\n");
    for it in iterations {
        for flow in &it.flows {
            out.push_str(&format!(
                "{:.6},{},{},{},{:.8},{:.6}\n",
                it.t, flow.link_name, flow.from, flow.to, flow.rate, flow.temp
            ));
        }
    }
    fs::write(path, out).expect("Не удалось записать CSV расходов");
}

fn write_png_pressures(iterations: &[IterationData], path: &str) {
    if iterations.is_empty() {
        return;
    }

    let root = BitMapBackend::new(path, (1000, 600)).into_drawing_area();
    root.fill(&WHITE).expect("Ошибка отрисовки");

    let max_t = iterations.last().unwrap().t;
    let mut data: Vec<Vec<(f64, f64)>> = vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for it in iterations {
        for tank in &it.tanks {
            if (1..=4).contains(&tank.id) {
                data[tank.id - 1].push((it.t, tank.p));
            }
        }
    }

    let (min_p, max_p) = data
        .iter()
        .flatten()
        .fold((f64::MAX, f64::MIN), |(mn, mx), (_, v)| (mn.min(*v), mx.max(*v)));
    let pad = (max_p - min_p).abs().max(1.0) * 0.05;

    let mut chart = ChartBuilder::on(&root)
        .margin(15)
        .caption("Давления от времени", ("sans-serif", 28))
        .x_label_area_size(40)
        .y_label_area_size(60)
        .build_cartesian_2d(0.0..max_t, (min_p - pad)..(max_p + pad))
        .expect("Ошибка построения графика");

    chart.configure_mesh()
        .x_desc("t, с")
        .y_desc("Давление, Па")
        .light_line_style(&WHITE.mix(0.3))
        .draw()
        .expect("Ошибка сетки");

    let colors = [&RED, &BLUE, &GREEN, &MAGENTA];
    for (i, series) in data.iter().enumerate() {
        chart
            .draw_series(LineSeries::new(series.clone(), colors[i]))
            .expect("Ошибка линии")
            .label(format!("P{}", i + 1))
            .legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], colors[i]));
    }

    chart.configure_series_labels()
        .border_style(&BLACK)
        .background_style(&WHITE.mix(0.8))
        .draw()
        .expect("Ошибка легенды");
}

fn write_png_temperatures(iterations: &[IterationData], path: &str) {
    if iterations.is_empty() {
        return;
    }

    let root = BitMapBackend::new(path, (1000, 600)).into_drawing_area();
    root.fill(&WHITE).expect("Ошибка отрисовки");

    let max_t = iterations.last().unwrap().t;
    let mut data: Vec<Vec<(f64, f64)>> = vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for it in iterations {
        for tank in &it.tanks {
            if (1..=4).contains(&tank.id) {
                data[tank.id - 1].push((it.t, tank.t));
            }
        }
    }

    let (min_t, max_t_val) = data
        .iter()
        .flatten()
        .fold((f64::MAX, f64::MIN), |(mn, mx), (_, v)| (mn.min(*v), mx.max(*v)));
    let pad = (max_t_val - min_t).abs().max(1.0) * 0.05;

    let mut chart = ChartBuilder::on(&root)
        .margin(15)
        .caption("Температуры от времени", ("sans-serif", 28))
        .x_label_area_size(40)
        .y_label_area_size(60)
        .build_cartesian_2d(0.0..max_t, (min_t - pad)..(max_t_val + pad))
        .expect("Ошибка построения графика");

    chart.configure_mesh()
        .x_desc("t, с")
        .y_desc("Температура, К")
        .light_line_style(&WHITE.mix(0.3))
        .draw()
        .expect("Ошибка сетки");

    let colors = [&RED, &BLUE, &GREEN, &MAGENTA];
    for (i, series) in data.iter().enumerate() {
        chart
            .draw_series(LineSeries::new(series.clone(), colors[i]))
            .expect("Ошибка линии")
            .label(format!("T{}", i + 1))
            .legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], colors[i]));
    }

    chart.configure_series_labels()
        .border_style(&BLACK)
        .background_style(&WHITE.mix(0.8))
        .draw()
        .expect("Ошибка легенды");
}

fn write_png_flows(iterations: &[IterationData], path: &str) {
    if iterations.is_empty() {
        return;
    }

    let mut series: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
    for it in iterations {
        for flow in &it.flows {
            let name = format!("{}→{}", flow.from, flow.to);
            series.entry(name).or_default().push((it.t, flow.rate));
        }
    }
    if series.is_empty() {
        return;
    }

    let (min_r, max_r) = series
        .values()
        .flatten()
        .fold((f64::MAX, f64::MIN), |(mn, mx), (_, v)| (mn.min(*v), mx.max(*v)));
    let pad = (max_r - min_r).abs().max(1e-9) * 0.1;
    let max_t = iterations.last().unwrap().t;

    let root = BitMapBackend::new(path, (1000, 600)).into_drawing_area();
    root.fill(&WHITE).expect("Ошибка отрисовки");

    let mut chart = ChartBuilder::on(&root)
        .margin(15)
        .caption("Расходы от времени", ("sans-serif", 28))
        .x_label_area_size(40)
        .y_label_area_size(60)
        .build_cartesian_2d(0.0..max_t, (min_r - pad)..(max_r + pad))
        .expect("Ошибка построения графика");

    chart.configure_mesh()
        .x_desc("t, с")
        .y_desc("Расход, кг/с")
        .light_line_style(&WHITE.mix(0.3))
        .draw()
        .expect("Ошибка сетки");

    for (i, (name, points)) in series.iter().enumerate() {
        let color = Palette99::pick(i);
        chart
            .draw_series(LineSeries::new(points.clone(), &color))
            .expect("Ошибка линии")
            .label(name.clone())
            .legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &color));
    }

    chart.configure_series_labels()
        .border_style(&BLACK)
        .background_style(&WHITE.mix(0.8))
        .draw()
        .expect("Ошибка легенды");
}

fn display_flow_label(link_name: &str) -> String {
    if let Some(rest) = link_name.strip_prefix('d') {
        format!("G{}", rest)
    } else {
        format!("G{}", link_name)
    }
}

fn write_png_flows_by_link(iterations: &[IterationData], path: &str) {
    if iterations.is_empty() {
        return;
    }

    let mut series: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
    for it in iterations {
        for flow in &it.flows {
            series
                .entry(flow.link_name.clone())
                .or_default()
                .push((it.t, flow.rate));
        }
    }
    if series.is_empty() {
        return;
    }

    let (min_r, max_r) = series
        .values()
        .flatten()
        .fold((f64::MAX, f64::MIN), |(mn, mx), (_, v)| (mn.min(*v), mx.max(*v)));
    let pad = (max_r - min_r).abs().max(1e-9) * 0.1;
    let max_t = iterations.last().unwrap().t;

    let root = BitMapBackend::new(path, (1000, 600)).into_drawing_area();
    root.fill(&WHITE).expect("Ошибка отрисовки");

    let mut chart = ChartBuilder::on(&root)
        .margin(15)
        .caption("Расходы по трубопроводам", ("sans-serif", 28))
        .x_label_area_size(40)
        .y_label_area_size(60)
        .build_cartesian_2d(0.0..max_t, (min_r - pad)..(max_r + pad))
        .expect("Ошибка построения графика");

    chart.configure_mesh()
        .x_desc("t, с")
        .y_desc("Расход, кг/с")
        .light_line_style(&WHITE.mix(0.3))
        .draw()
        .expect("Ошибка сетки");

    for (i, (name, points)) in series.iter().enumerate() {
        let color = Palette99::pick(i);
        chart
            .draw_series(LineSeries::new(points.clone(), &color))
            .expect("Ошибка линии")
            .label(display_flow_label(name))
            .legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &color));
    }

    chart.configure_series_labels()
        .border_style(&BLACK)
        .background_style(&WHITE.mix(0.8))
        .draw()
        .expect("Ошибка легенды");
}

fn write_png_concentration(
    iterations: &[IterationData],
    path: &str,
    title: &str,
    label: &str,
    selector: fn(&IterationData) -> f64,
) {
    if iterations.is_empty() {
        return;
    }
    let mut points: Vec<(f64, f64)> = Vec::new();
    for it in iterations {
        let value = selector(it);
        points.push((it.t, value));
    }

    let max_t = iterations.last().unwrap().t;
    let root = BitMapBackend::new(path, (1000, 600)).into_drawing_area();
    root.fill(&WHITE).expect("Ошибка отрисовки");

    let mut chart = ChartBuilder::on(&root)
        .margin(15)
        .caption(title, ("sans-serif", 28))
        .x_label_area_size(40)
        .y_label_area_size(60)
        .build_cartesian_2d(0.0..max_t, 0.0..100.0)
        .expect("Ошибка построения графика");

    chart
        .configure_mesh()
        .x_desc("t, с")
        .y_desc("Содержание, %")
        .light_line_style(&WHITE.mix(0.3))
        .draw()
        .expect("Ошибка сетки");

    let color = Palette99::pick(0);
    chart
        .draw_series(LineSeries::new(points, &color))
        .expect("Ошибка линии")
        .label(label.to_string())
        .legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &color));

    chart
        .configure_series_labels()
        .border_style(&BLACK)
        .background_style(&WHITE.mix(0.8))
        .draw()
        .expect("Ошибка легенды");
}

fn write_png_helium_concentration(iterations: &[IterationData], path: &str) {
    write_png_concentration(
        iterations,
        path,
        "Концентрация гелия (камера 1)",
        "gHe, %",
        |it| {
            let total = it.mix_air + it.mix_helium;
            if total > 0.0 {
                it.mix_helium / total * 100.0
            } else {
                0.0
            }
        },
    );
}

fn write_png_air_concentration(iterations: &[IterationData], path: &str) {
    write_png_concentration(
        iterations,
        path,
        "Концентрация воздуха (камера 1)",
        "gV, %",
        |it| {
            let total = it.mix_air + it.mix_helium;
            if total > 0.0 {
                it.mix_air / total * 100.0
            } else {
                0.0
            }
        },
    );
}

pub fn write_all_graphs(iterations: &[IterationData]) {
    write_csv_pressures(iterations, "pressures.csv");
    write_csv_temperatures(iterations, "temperatures.csv");
    write_csv_flows(iterations, "flows.csv");
    write_png_pressures(iterations, "pressures.png");
    write_png_temperatures(iterations, "temperatures.png");
    write_png_flows(iterations, "flows.png");
    write_png_flows_by_link(iterations, "flows_by_link.png");
    write_png_helium_concentration(iterations, "helium_concentration.png");
    write_png_air_concentration(iterations, "air_concentration.png");
}

