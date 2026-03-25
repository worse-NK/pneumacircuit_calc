use std::fs;

mod plots;

// Газовые константы
const R_AIR: f64 = 287.0;        // Газовая постоянная воздуха, Дж/(кг·К)
const R_HELIUM: f64 = 2077.0;    // Газовая постоянная гелия, Дж/(кг·К)

// Постоянные адиабаты
const KAPPA_AIR: f64 = 1.4;      // Показатель адиабаты для воздуха
const KAPPA_HELIUM: f64 = 1.67;  // Показатель адиабаты для гелия

// Степень свободы газа
const ALPHA: f64 = 6.0;           // α - степень свободы газа, Вт/(м²·К)

// Структура для описания потока газа
#[derive(Debug, Clone)]
struct Flow {
    pub(crate) from: usize,    // номер емкости-источника
    pub(crate) to: usize,      // номер емкости-приемника  
    pub(crate) rate: f64,      // расход G, кг/с
    pub(crate) temp: f64,      // температура потока, К
    pub(crate) link_name: String, // имя трубопровода (d12, d34 и т.п.)
}

// Тип газа в емкости
#[derive(Debug, Clone, Copy)]
pub(crate) enum GasType {
    Air,
    Helium,
}

impl GasType {
    fn r(self) -> f64 {
        match self {
            GasType::Air => R_AIR,
            GasType::Helium => R_HELIUM,
        }
    }

}

// Описание резервуара
#[derive(Debug, Clone)]
pub(crate) struct Tank {
    pub(crate) id: usize,
    pub(crate) p: f64,
    pub(crate) t: f64,
    pub(crate) v: f64,
    pub(crate) gas: GasType,
    pub(crate) m_air: f64,
    pub(crate) m_helium: f64,
}

// Описание соединения между резервуарами
#[derive(Debug, Clone)]
struct Link {
    name: String,
    from: usize,
    to: usize,
    d: f64,
    mu: f64,
    open: bool,
}

// Схема системы
#[derive(Debug, Clone)]
struct Scheme {
    scheme: String,
    variant: String,
    tanks: Vec<Tank>,
    links: Vec<Link>,
}

// ==== Базовые расчеты ====
// Функция для расчета эквивалентной площади (площадь круга)
fn calculate_area(diameter: f64) -> f64 {
    std::f64::consts::PI * (diameter / 2.0).powi(2)
}

// Функция для расчета β критической
// β критическая = (2/(κ+1))^(κ/(κ-1))
fn calculate_beta_critical(kappa: f64) -> f64 {
    (2.0 / (kappa + 1.0)).powf(kappa / (kappa - 1.0))
}

// Функция для расчета F (F = f * μ)
fn calculate_f(f: f64, mu: f64) -> f64 {
    f * mu
}

// Функция для расчета S (поверхностный теплообмен)
// S = π * (6V/π)^(2/3)
fn calculate_s(volume: f64) -> f64 {
    std::f64::consts::PI * (6.0 * volume / std::f64::consts::PI).powf(2.0 / 3.0)
}

// Функция для расчета расхода по формуле Сен-Венана-Ванселя
// G = f * μ * P_max * √[ (2k / ((k-1)RT_max)) * ( (P_min/P_max)^(2/k) - (P_min/P_max)^((k+1)/k) ) ] при β ≥ β_кр
// G = f * μ * P_max * √[ (2k / ((k-1)RT_max)) * ( (β_кр)^(2/k) - (β_кр)^((k+1)/k) ) ] при β < β_кр
fn calculate_flow_rate_san_venan(
    f: f64,
    mu: f64,
    p1: f64,
    p2: f64,
    k_max: f64,
    r_max: f64,
    t_max: f64,
    beta_critical: f64,
) -> f64 {
    // Определяем P_max и P_min
    let (p_max, p_min) = if p1 > p2 { (p1, p2) } else { (p2, p1) };
    let beta = p_min / p_max;  // β = P_min/P_max
    let coefficient = (2.0 * k_max) / ((k_max - 1.0) * r_max * t_max);

    let pressure_term = if beta >= beta_critical {
        // Докритическое течение: используем P_min/P_max
        let p_ratio = p_min / p_max;
        p_ratio.powf(2.0 / k_max) - p_ratio.powf((k_max + 1.0) / k_max)
    } else {
        // Критическое течение: используем β_кр
        beta_critical.powf(2.0 / k_max) - beta_critical.powf((k_max + 1.0) / k_max)
    };

    f * mu * p_max * (coefficient * pressure_term).sqrt()
}

fn gas_props(gas: GasType) -> (f64, f64) {
    match gas {
        GasType::Air => (R_AIR, KAPPA_AIR),
        GasType::Helium => (R_HELIUM, KAPPA_HELIUM),
    }
}

fn legacy_mix_fractions(tank: &Tank, mix_air: f64, mix_helium: f64) -> (f64, f64) {
    if tank.id == 1 {
        let total = mix_air + mix_helium;
        if total > 0.0 {
            (mix_air / total, mix_helium / total)
        } else {
            match tank.gas {
                GasType::Air => (1.0, 0.0),
                GasType::Helium => (0.0, 1.0),
            }
        }
    } else {
        match tank.gas {
            GasType::Air => (1.0, 0.0),
            GasType::Helium => (0.0, 1.0),
        }
    }
}

fn legacy_mix_props(tank: &Tank, mix_air: f64, mix_helium: f64) -> (f64, f64, f64) {
    let (r, k) = if tank.id == 1 {
        let total = mix_air + mix_helium;
        if total > 0.0 {
            let g_helium = mix_helium / total;
            let g_air = 1.0 - g_helium;
            (
                R_HELIUM * g_helium + R_AIR * g_air,
                KAPPA_HELIUM * g_helium + KAPPA_AIR * g_air,
            )
        } else {
            gas_props(tank.gas)
        }
    } else {
        gas_props(tank.gas)
    };
    let beta_crit = calculate_beta_critical(k);
    (r, k, beta_crit)
}

// Функция для определения потоков для данной емкости
fn get_flows_for_tank(tank_id: usize, flows: &[Flow]) -> (Vec<Flow>, Vec<Flow>) {
    let mut inflows = Vec::new();
    let mut outflows = Vec::new();

    for flow in flows {
        if flow.to == tank_id {
            inflows.push(flow.clone());
        }
        if flow.from == tank_id {
            outflows.push(flow.clone());
        }
    }

    (inflows, outflows)
}

// Функция для расчета параметров потоков G_p, G_y, T_p, T_y
fn calculate_flow_parameters(inflows: &[Flow], outflows: &[Flow], tank_temp: f64) -> (f64, f64, f64, f64) {
    // G_p - суммарный входящий расход
    let gp = inflows.iter().map(|f| f.rate).sum::<f64>();

    // G_y - суммарный выходящий расход  
    let gy = outflows.iter().map(|f| f.rate).sum::<f64>();

    // T_p - средняя температура входящих потоков
    let tp = if gp > 0.0 {
        inflows.iter().map(|f| f.temp * f.rate).sum::<f64>() / gp
    } else {
        tank_temp
    };

    // T_y - температура выходящих потоков (текущая температура в емкости)
    let ty = tank_temp;

    (gp, gy, tp, ty)
}

// Функция решения дифференциальных уравнений методом Эйлера
fn solve_differential_equations(
    p_old: f64, t_old: f64, v: f64, k: f64, r: f64,
    gp: f64, gy: f64, tp: f64, ty: f64, dq_dt: f64, dt: f64
) -> (f64, f64) {
    // 1. Расчет dP/dt = (k/V) * [R(T_p G_p - T_y G_y) + (dQ/dt)(k-1)]
    let dp_dt = (k / v) * (r * (tp * gp - ty * gy) + dq_dt * (k - 1.0));

    // 2. Расчет dT/dt = (T/(PV)) * [V(dP/dt) - RT(G_p - G_y) + (dQ/dt)(k-1)]
    let dt_dt = (t_old / (p_old * v)) * (v * dp_dt - r * t_old * (gp - gy) + dq_dt * (k - 1.0));

    // 3. Метод Эйлера: y_new = y_old + dy/dt * dt
    let p_new = p_old + dp_dt * dt;
    let t_new = t_old + dt_dt * dt;

    (p_new, t_new)
}

// ==== Универсальная логика для схемы ====
#[derive(Debug, Clone)]
pub(crate) struct IterationData {
    pub(crate) t: f64,
    pub(crate) tanks: Vec<Tank>,
    pub(crate) flows: Vec<Flow>,
    pub(crate) mix_air: f64,
    pub(crate) mix_helium: f64,
}
fn tank_index(scheme: &Scheme, id: usize) -> usize {
    scheme
        .tanks
        .iter()
        .position(|tank| tank.id == id)
        .expect("Не найден резервуар с указанным id")
}

fn build_components(scheme: &Scheme) -> Vec<Vec<usize>> {
    let n = scheme.tanks.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];

    for link in &scheme.links {
        if link_area(link) <= 0.0 {
            continue;
        }
        let i = tank_index(scheme, link.from);
        let j = tank_index(scheme, link.to);
        adj[i].push(j);
        adj[j].push(i);
    }

    let mut visited = vec![false; n];
    let mut components = Vec::new();

    for i in 0..n {
        if visited[i] {
            continue;
        }
        let mut stack = vec![i];
        visited[i] = true;
        let mut group = Vec::new();
        while let Some(idx) = stack.pop() {
            group.push(scheme.tanks[idx].id);
            for &next in &adj[idx] {
                if !visited[next] {
                    visited[next] = true;
                    stack.push(next);
                }
            }
        }
        components.push(group);
    }

    components
}

fn link_area(link: &Link) -> f64 {
    if link.open {
        calculate_area(link.d)
    } else {
        0.0
    }
}

fn mixing_link_gas(scheme: &Scheme, link_name: &str, mixing_id: usize) -> Option<GasType> {
    let link = scheme.links.iter().find(|l| l.name == link_name)?;
    let other_id = if link.from == mixing_id {
        link.to
    } else if link.to == mixing_id {
        link.from
    } else {
        return None;
    };
    let other_tank = scheme
        .tanks
        .iter()
        .find(|t| t.id == other_id)
        .expect("Не найден резервуар для трубопровода");
    Some(other_tank.gas)
}

fn analyze_scheme_channels(scheme: &Scheme, mix_air: f64, mix_helium: f64) {
    println!("\n--- АНАЛИЗ ОТКРЫТЫХ КАНАЛОВ ---");

    for link in &scheme.links {
        let idx_from = tank_index(scheme, link.from);
        let idx_to = tank_index(scheme, link.to);
        let tank_from = &scheme.tanks[idx_from];
        let tank_to = &scheme.tanks[idx_to];

        let f = link_area(link);
        if f <= 0.0 {
            println!("\nКанал {} ({}-{}) перекрыт: f = 0", link.name, link.from, link.to);
            continue;
        }

        let (p_max, p_min, t_max, tank_max) = if tank_from.p >= tank_to.p {
            (tank_from.p, tank_to.p, tank_from.t, tank_from)
        } else {
            (tank_to.p, tank_from.p, tank_to.t, tank_to)
        };

        let beta = p_min / p_max;
        let (r_max, k_max, beta_crit) = legacy_mix_props(tank_max, mix_air, mix_helium);
        let direction = if tank_from.p >= tank_to.p {
            format!("{}→{}", link.from, link.to)
        } else {
            format!("{}→{}", link.to, link.from)
        };

        let flow_type = if beta >= beta_crit { "докритическое" } else { "критическое" };

        let flow_rate = calculate_flow_rate_san_venan(
            f,
            link.mu,
            tank_from.p,
            tank_to.p,
            k_max,
            r_max,
            t_max,
            beta_crit,
        );

        println!("\nКанал {} ({}-{}) открыт:", link.name, link.from, link.to);
        println!("  P₁ = {:.0} Па, P₂ = {:.0} Па", tank_from.p, tank_to.p);
        println!("  T₁ = {:.0} К, T₂ = {:.0} К", tank_from.t, tank_to.t);
        println!("  f = {:.8} м², μ = {:.2}", f, link.mu);
        println!("  P_max = {:.0} Па, P_min = {:.0} Па", p_max, p_min);
        println!("  β = P_min/P_max = {:.6}", beta);
        println!("  β_крит = {:.6}", beta_crit);
        println!("  Направление: {}", direction);
        println!("  Тип течения: {} (β {} β_крит)", flow_type, if beta >= beta_crit { "≥" } else { "<" });
        println!("  Расход G{} = {:.8} кг/с", link.name, flow_rate);
    }
}

fn create_flows_from_scheme(scheme: &Scheme, mix_air: f64, mix_helium: f64) -> Vec<Flow> {
    let mut flows = Vec::new();

    for link in &scheme.links {
        let f = link_area(link);
        if f <= 0.0 {
            continue;
        }

        let idx_from = tank_index(scheme, link.from);
        let idx_to = tank_index(scheme, link.to);
        let tank_from = &scheme.tanks[idx_from];
        let tank_to = &scheme.tanks[idx_to];

        let (_p_max, _p_min, t_max, tank_max, from_id, to_id, flow_temp) =
            if tank_from.p >= tank_to.p {
                (
                    tank_from.p,
                    tank_to.p,
                    tank_from.t,
                    tank_from,
                    link.from,
                    link.to,
                    tank_from.t,
                )
        } else {
                (
                    tank_to.p,
                    tank_from.p,
                    tank_to.t,
                    tank_to,
                    link.to,
                    link.from,
                    tank_to.t,
                )
        };

        let (r_max, k_max, beta_crit) = legacy_mix_props(tank_max, mix_air, mix_helium);
        let flow_rate = calculate_flow_rate_san_venan(
            f,
            link.mu,
            tank_from.p,
            tank_to.p,
            k_max,
            r_max,
            t_max,
            beta_crit,
        );

        flows.push(Flow {
            from: from_id,
            to: to_id,
            rate: flow_rate,
            temp: flow_temp,
            link_name: link.name.clone(),
        });
    }

    flows
}

fn calculate_new_tanks(
    scheme: &Scheme,
    flows: &[Flow],
    alpha: f64,
    ts: f64,
    dt: f64,
    heat_exchange_enabled: bool,
    mix_air: f64,
    mix_helium: f64,
) -> Vec<Tank> {
    let mut new_tanks = Vec::with_capacity(scheme.tanks.len());

    for tank in &scheme.tanks {
        let (inflows, outflows) = get_flows_for_tank(tank.id, flows);
        let (gp, gy, tp, ty) = calculate_flow_parameters(&inflows, &outflows, tank.t);

        let (r_mix, k_mix, _beta_crit) = legacy_mix_props(tank, mix_air, mix_helium);

        let dq_dt = if heat_exchange_enabled {
            let s = calculate_s(tank.v);
            alpha * s * (ts - tank.t)
        } else {
            0.0
        };

        let (p_new, t_new) = solve_differential_equations(
            tank.p,
            tank.t,
            tank.v,
            k_mix,
            r_mix,
            gp,
            gy,
            tp,
            ty,
            dq_dt,
            dt,
        );

        new_tanks.push(Tank {
            id: tank.id,
            p: p_new,
            t: t_new,
            v: tank.v,
            gas: tank.gas,
            m_air: tank.m_air,
            m_helium: tank.m_helium,
        });
    }

    new_tanks
}

fn iterative_calculation_scheme(
    scheme: &Scheme,
    alpha: f64,
    ts: f64,
    dt: f64,
    max_iterations: usize,
    convergence_threshold: f64,
    heat_exchange_enabled: bool,
) -> (Vec<IterationData>, usize) {
    let mut results: Vec<IterationData> = Vec::new();
    let mut current = scheme.clone();
    let mut iteration: usize = 0;
    let mut mix_air = 0.0;
    let mut mix_helium = 0.0;
    let components = build_components(scheme);

    println!("\n--- ИТЕРАЦИОННЫЙ РАСЧЕТ ---");
    println!(
        "Критерий сходимости: |P_max - P_min| / P_max < {:.1}%",
        convergence_threshold * 100.0
    );

    loop {
        iteration += 1;
        println!("\nИтерация {} (t = {}с):", iteration, iteration);
        println!("  --- АНАЛИЗ КАНАЛОВ ---");
        analyze_scheme_channels(&current, mix_air, mix_helium);

        let flows = create_flows_from_scheme(&current, mix_air, mix_helium);

        let mut add_air = 0.0;
        let mut add_helium = 0.0;
        for flow in &flows {
            let gas = match mixing_link_gas(&current, &flow.link_name, 1) {
                Some(gas) => gas,
                None => continue,
            };
            match gas {
                GasType::Air => add_air += flow.rate,
                GasType::Helium => add_helium += flow.rate,
            }
        }
        mix_air += add_air * dt;
        mix_helium += add_helium * dt;

        let new_tanks = calculate_new_tanks(
            &current,
            &flows,
            alpha,
            ts,
            dt,
            heat_exchange_enabled,
            mix_air,
            mix_helium,
        );
        let mut next = current.clone();
        next.tanks = new_tanks;

        let p_max = next
            .tanks
            .iter()
            .map(|t| t.p)
            .fold(f64::MIN, f64::max);
        let p_min = next
            .tanks
            .iter()
            .map(|t| t.p)
            .fold(f64::MAX, f64::min);
        let relative_difference = (p_max - p_min) / p_max;

        for tank in &next.tanks {
            println!("  P{} = {:.0} Па, T{} = {:.1} К", tank.id, tank.p, tank.id, tank.t);
        }
        if let Some(mix_tank) = next.tanks.iter().find(|t| t.id == 1 && t.v > 0.0) {
            let (y_air, y_helium) = legacy_mix_fractions(mix_tank, mix_air, mix_helium);
            println!(
                "  Состав камеры 1: воздух {:.2}%, гелий {:.2}%",
                y_air * 100.0,
                y_helium * 100.0
            );
        }
        println!("  P_max = {:.0} Па, P_min = {:.0} Па", p_max, p_min);
        println!("  Относительная разность: {:.3}%", relative_difference * 100.0);

        let mut all_groups_converged = true;
        for group in &components {
            if group.len() <= 1 {
                continue;
            }
            let mut g_max = f64::MIN;
            let mut g_min = f64::MAX;
            for id in group {
                let t = next
                    .tanks
                    .iter()
                    .find(|t| t.id == *id)
                    .expect("Не найден резервуар в группе");
                g_max = g_max.max(t.p);
                g_min = g_min.min(t.p);
            }
            let denom = g_max.abs().max(1.0);
            let rel = (g_max - g_min) / denom;
            if rel >= convergence_threshold {
                all_groups_converged = false;
                break;
            }
        }

        results.push(IterationData {
            t: (iteration.saturating_sub(1) as f64) * dt,
            tanks: next.tanks.clone(),
            flows: flows.clone(),
            mix_air,
            mix_helium,
        });
        current = next;

        if all_groups_converged {
            println!("  ✓ Сходимость достигнута!");
            break;
        }
        if iteration >= max_iterations {
            println!("  ⚠ Достигнуто максимальное количество итераций ({})", max_iterations);
            break;
        }
    }

    (results, iteration)
}

// ==== Чтение схемы из файла ====
fn parse_gas(value: &str) -> GasType {
    match value.trim().to_lowercase().as_str() {
        "air" | "воздух" => GasType::Air,
        "helium" | "гелий" => GasType::Helium,
        other => panic!("Неизвестный газ: {}", other),
    }
}

fn parse_bool(value: &str) -> bool {
    match value.trim().to_lowercase().as_str() {
        "true" | "1" | "yes" | "y" | "да" => true,
        "false" | "0" | "no" | "n" | "нет" => false,
        other => panic!("Неизвестное булево значение: {}", other),
    }
}

fn parse_kv(line: &str) -> (String, String) {
    let mut parts = line.splitn(2, '=');
    let key = parts.next().unwrap_or("").trim().to_string();
    let value = parts.next().unwrap_or("").trim().to_string();
    (key, value)
}

fn read_scheme_from_file(path: &str) -> Scheme {
    let contents = fs::read_to_string(path)
        .unwrap_or_else(|_| panic!("Не удалось прочитать файл схемы: {}", path));

    let mut tanks = Vec::new();
    let mut links = Vec::new();
    let mut scheme_name = "неизвестно".to_string();
    let mut variant_name = "неизвестно".to_string();

    for (idx, raw_line) in contents.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if line.starts_with("scheme=") {
            scheme_name = line.trim_start_matches("scheme=").trim().to_string();
            continue;
        }
        if line.starts_with("variant=") {
            variant_name = line.trim_start_matches("variant=").trim().to_string();
            continue;
        }

        let mut parts = line.split(',');
        let kind = parts
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();

        let mut fields = std::collections::HashMap::new();
        for part in parts {
            let (k, v) = parse_kv(part);
            if !k.is_empty() {
                fields.insert(k, v);
            }
        }

        match kind.as_str() {
            "tank" => {
                let id: usize = fields
                    .get("id")
                    .unwrap_or_else(|| panic!("tank: нет id (строка {})", idx + 1))
                    .parse()
                    .unwrap();
                let p: f64 = fields
                    .get("p")
                    .unwrap_or_else(|| panic!("tank: нет p (строка {})", idx + 1))
                    .parse()
                    .unwrap();
                let t: f64 = fields
                    .get("t")
                    .unwrap_or_else(|| panic!("tank: нет t (строка {})", idx + 1))
                    .parse()
                    .unwrap();
                let v: f64 = fields
                    .get("v")
                    .unwrap_or_else(|| panic!("tank: нет v (строка {})", idx + 1))
                    .parse()
                    .unwrap();
                let gas = parse_gas(
                    fields
                        .get("gas")
                        .unwrap_or_else(|| panic!("tank: нет gas (строка {})", idx + 1)),
                );

                let m_total = p * v / (gas.r() * t);
                let (m_air, m_helium) = match gas {
                    GasType::Air => (m_total, 0.0),
                    GasType::Helium => (0.0, m_total),
                };

                tanks.push(Tank {
                    id,
                    p,
                    t,
                    v,
                    gas,
                    m_air,
                    m_helium,
                });
            }
            "link" => {
                let name = fields
                    .get("name")
                    .unwrap_or_else(|| panic!("link: нет name (строка {})", idx + 1))
                    .clone();
                let from: usize = fields
                    .get("from")
                    .unwrap_or_else(|| panic!("link: нет from (строка {})", idx + 1))
                    .parse()
                    .unwrap();
                let to: usize = fields
                    .get("to")
                    .unwrap_or_else(|| panic!("link: нет to (строка {})", idx + 1))
                    .parse()
                    .unwrap();
                let d: f64 = fields
                    .get("d")
                    .unwrap_or_else(|| panic!("link: нет d (строка {})", idx + 1))
                    .parse()
                    .unwrap();
                let mu: f64 = fields
                    .get("mu")
                    .unwrap_or_else(|| panic!("link: нет mu (строка {})", idx + 1))
                    .parse()
                    .unwrap();
                let open = parse_bool(
                    fields
                        .get("open")
                        .unwrap_or_else(|| panic!("link: нет open (строка {})", idx + 1)),
                );

                links.push(Link {
                    name,
                    from,
                    to,
                    d,
                    mu,
                    open,
                });
            }
            other => panic!("Неизвестный тип строки '{}' (строка {})", other, idx + 1),
        }
    }

    if tanks.len() != 4 {
        panic!("Ожидается 4 резервуара, найдено: {}", tanks.len());
    }

    Scheme {
        scheme: scheme_name,
        variant: variant_name,
        tanks,
        links,
    }
}


fn main() {
    println!("Программа расчета течения газа в пневмосистеме");
    let heat_exchange_enabled = true;
    // === 1. Исходные условия и схема ===
    let scheme_path = "scheme_variant2_9.txt";
    let scheme = read_scheme_from_file(scheme_path);
    println!("Схема {}, Вариант {}", scheme.scheme, scheme.variant);
    println!();

    println!("=== УСЛОВИЯ ===");
    for tank in &scheme.tanks {
        println!(
            "Емкость {}: P = {:.0} Па, T = {:.0} К, V = {:.6} м³",
            tank.id, tank.p, tank.t, tank.v
        );
    }
    println!("\nСоединения:");
    for link in &scheme.links {
        println!(
            "{} ({}-{}): d = {:.6} м, μ = {:.2}, {}",
            link.name,
            link.from,
            link.to,
            link.d,
            link.mu,
            if link.open { "открыт" } else { "перекрыт" }
        );
    }

    // === 2. Предварительные расчеты ===
    println!("\n=== ПРЕДВАРИТЕЛЬНЫЕ РАСЧЕТЫ ===");
    for link in &scheme.links {
        let f = link_area(link);
        let f_calc = calculate_f(f, link.mu);
        println!("{}: f = {:.8} м², F = f·μ = {:.8}", link.name, f, f_calc);
    }
    for tank in &scheme.tanks {
        let s = calculate_s(tank.v);
        println!("S{} = {:.8} м²", tank.id, s);
    }

    // === 3. Итерационный расчет ===
    let ts = 300.0;
    let dt = 0.001;
    let (results, iterations) = iterative_calculation_scheme(
        &scheme,
        ALPHA,
        ts,
        dt,
        1000000,
        0.05,
        heat_exchange_enabled,
    );

    println!("\n--- ИТОГОВЫЕ РЕЗУЛЬТАТЫ ---");
    println!("Количество итераций: {}", iterations);
    if let Some(last) = results.last() {
        println!("Финальные параметры:");
        for tank in &last.tanks {
            println!("P{} = {:.0} Па, T{} = {:.1} К", tank.id, tank.p, tank.id, tank.t);
        }
        if let Some(mix_tank) = last.tanks.iter().find(|t| t.id == 1 && t.v > 0.0) {
            let total = last.mix_air + last.mix_helium;
            if total > 0.0 {
                let g_air = last.mix_air / total * 100.0;
                let g_helium = last.mix_helium / total * 100.0;
                println!("Состав камеры 1: воздух {:.2}%, гелий {:.2}%", g_air, g_helium);
            } else {
                let (g_air, g_helium) = legacy_mix_fractions(mix_tank, 0.0, 0.0);
                println!(
                    "Состав камеры 1: воздух {:.2}%, гелий {:.2}%",
                    g_air * 100.0,
                    g_helium * 100.0
                );
            }
        }
        let p_max = last.tanks.iter().map(|t| t.p).fold(f64::MIN, f64::max);
        let p_min = last.tanks.iter().map(|t| t.p).fold(f64::MAX, f64::min);
        let diff = (p_max - p_min) / p_max * 100.0;
        println!("Финальная относительная разность: {:.3}%", diff);
    }

    // === 5. Графики ===
    plots::write_all_graphs(&results);
    println!("\nГрафики сохранены:");
    println!("  pressures.png, temperatures.png, flows.png, flows_by_link.png");

    println!("\n=== РАСЧЕТЫ ЗАВЕРШЕНЫ ===");
} 
